mod activity;
mod cache;
pub mod commands;
mod history;
mod model;
mod net;
mod recent;
mod setter;
mod sources;

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use tokio::sync::watch;

use crate::paths::{self, Root};
use crate::settings::FitMode;

pub use activity::{ActivityLog, Entry as ActivityEntry};
pub use cache::{clear_thumbs, thumb_cache_size};
pub use history::{restore_original, undo, Desktop, HistoryView, Restored, Screen};
pub use model::{
    Applied, DisplaySize, GalleryItem, Rendition, SearchPage, SearchParams, UserError, WallId,
};
pub use setter::{largest_display, set_wallpaper, NativeDesktop};

/// The recent row, read from disk so it shows before Wallpaper finishes opening.
pub fn recent_items(root: &Root) -> Vec<GalleryItem> {
    recent::load(root).public()
}

pub fn history_view(root: &Root, desktop: &dyn Desktop) -> HistoryView {
    history::load(root).view(desktop.supported())
}

/// Every file an undo or restore may put back.
pub fn history_files(root: &Root) -> Vec<std::path::PathBuf> {
    history::load(root).pinned()
}

#[cfg(debug_assertions)]
pub use setter::current_wallpaper;

#[cfg(test)]
pub use net::testing::scratch;

pub use model::Credit;
pub use sources::SourceInfo;

use model::{GalleryQuery, ResolvedSearch, SourceFilter, StoredItem, StoredPage};
use net::{LiveTransport, Net, SharedTransport};
use sources::Registry;

/// `$APPDATA/sources.json`: a person's own optional API keys. Mode 0600, never
/// logged, sent only to the source it belongs to.
#[derive(Default, serde::Serialize, serde::Deserialize)]
struct SourceKeys {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    smithsonian: Option<String>,
}

fn keys_path(root: &Root) -> std::path::PathBuf {
    root.dir().join("sources.json")
}

fn read_keys(root: &Root) -> SourceKeys {
    std::fs::read(keys_path(root))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn write_keys(root: &Root, keys: &SourceKeys) -> Result<(), UserError> {
    let failed = || UserError::new("key_failed");
    let path = keys_path(root);
    if keys.smithsonian.is_none() {
        return match std::fs::remove_file(&path) {
            Err(err) if err.kind() != std::io::ErrorKind::NotFound => Err(failed()),
            _ => Ok(()),
        };
    }
    let bytes = serde_json::to_vec(keys).map_err(|_| failed())?;
    paths::write_atomic(&path, &bytes).map_err(|_| failed())
}

pub struct WallpaperEngine {
    root: Root,
    net: Arc<Net>,
    sources: Registry,
    display: Option<DisplaySize>,
    catalog: Mutex<HashMap<WallId, StoredItem>>,
    search_job: Mutex<Option<SearchJob>>,
    prefetch_gen: AtomicU64,
}

struct SearchJob {
    resolved: ResolvedSearch,
    rx: watch::Receiver<Option<Result<SearchPage, UserError>>>,
}

impl WallpaperEngine {
    pub fn open(root: Root, display: Option<DisplaySize>) -> Arc<Self> {
        Self::with_transport(root, Arc::new(LiveTransport::new()), display)
    }

    pub fn with_transport(
        root: Root,
        transport: SharedTransport,
        display: Option<DisplaySize>,
    ) -> Arc<Self> {
        let net = Arc::new(Net::new(transport, root.dir()));
        let sources = Registry::new(read_keys(&root).smithsonian);
        Arc::new(Self {
            root,
            net,
            sources,
            display,
            catalog: Mutex::new(HashMap::new()),
            search_job: Mutex::new(None),
            prefetch_gen: AtomicU64::new(0),
        })
    }

    pub fn start_default_search(self: &Arc<Self>) {
        let this = Arc::clone(self);
        tokio::spawn(async move {
            let _ = this
                .search(SearchParams {
                    query: String::new(),
                    categories: "111".into(),
                    sorting: "toplist".into(),
                    page: 1,
                    ..Default::default()
                })
                .await;
        });
    }

    pub fn sources_info(&self) -> Vec<SourceInfo> {
        self.sources.info()
    }

    pub fn activity(&self, limit: usize) -> Vec<ActivityEntry> {
        self.net.activity().list(limit)
    }

    pub fn clear_activity(&self) {
        self.net.activity().clear();
    }

    /// Stores (or with `None`, removes) a person's own Smithsonian key. A key
    /// that is not 20 to 64 letters and digits is refused, not stored.
    pub fn set_source_key(&self, source: &str, key: Option<String>) -> Result<(), UserError> {
        if source != "smithsonian" {
            return Err(UserError::bad());
        }
        let key = match key.filter(|key| !key.trim().is_empty()) {
            Some(raw) => Some(sources::smithsonian::clean_key(raw).ok_or_else(UserError::bad)?),
            None => None,
        };
        static KEYS: Mutex<()> = Mutex::new(());
        let _guard = KEYS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        write_keys(
            &self.root,
            &SourceKeys {
                smithsonian: key.clone(),
            },
        )?;
        self.sources.set_smithsonian_key(key);
        Ok(())
    }

    /// The credit for one item: from the search answer, or for ESA from the
    /// image's own page (one cached request).
    pub async fn credit(&self, id: &WallId) -> Result<Option<Credit>, UserError> {
        let item = self.item(id)?;
        let Some(source) = self.sources.for_item(id) else {
            return Ok(None);
        };
        let credit = source.credit(&item, &self.net).await;
        if let Some(found) = &credit {
            if item.credit.as_ref() != Some(found) {
                let mut catalog = self.catalog.lock().expect("catalog");
                if let Some(entry) = catalog.get_mut(id) {
                    entry.credit = Some(found.clone());
                }
            }
        }
        Ok(credit)
    }

    pub fn cached_first_page(&self) -> Option<SearchPage> {
        let page = cache::read_last_page(&self.root)?;
        self.remember(&page);
        Some(page.public())
    }

    pub async fn search(self: &Arc<Self>, params: SearchParams) -> Result<SearchPage, UserError> {
        let query = GalleryQuery::parse(&params)?;
        let resolved = ResolvedSearch::from_query(query, self.display);
        let rx = {
            let mut slot = self.search_job.lock().expect("search");
            // Joins the same search only while it runs. A finished one is asked
            // again: the day cache answers for every source that did reply.
            let running = slot
                .as_ref()
                .filter(|job| job.resolved == resolved && job.rx.has_changed().is_ok());
            if let Some(job) = running {
                job.rx.clone()
            } else {
                self.prefetch_gen.fetch_add(1, Ordering::Relaxed);
                let (tx, rx) = watch::channel(None);
                *slot = Some(SearchJob {
                    resolved: resolved.clone(),
                    rx: rx.clone(),
                });
                let this = Arc::clone(self);
                let task = resolved.clone();
                tokio::spawn(async move {
                    let result = this.fetch_search(&task).await;
                    let _ = tx.send(Some(result));
                });
                rx
            }
        };
        wait_search(rx).await
    }

    pub fn prefetch_page(self: &Arc<Self>, params: SearchParams) {
        let Ok(query) = GalleryQuery::parse(&params) else {
            return;
        };
        // Other sources have small hourly budgets; only Wallhaven pages ahead.
        if query.source != SourceFilter::Wallhaven {
            return;
        }
        let resolved = ResolvedSearch::from_query(query, self.display);
        let token = self.begin_prefetch();
        let this = Arc::clone(self);
        tokio::spawn(async move {
            if !this.prefetch_current(token) {
                return;
            }
            let Ok(stored) = this.fetch_stored(&resolved).await else {
                return;
            };
            if !this.prefetch_current(token) {
                return;
            }
            this.remember(&stored);
            for item in stored.items {
                if !this.prefetch_current(token) {
                    return;
                }
                let _ = cache::download_thumb(
                    &this.root,
                    &this.net,
                    &item.id,
                    item.thumb(Rendition::Small),
                    Rendition::Small,
                )
                .await;
            }
        });
    }

    pub fn begin_prefetch(&self) -> u64 {
        self.prefetch_gen.fetch_add(1, Ordering::Relaxed) + 1
    }

    pub fn prefetch_current(&self, token: u64) -> bool {
        self.prefetch_gen.load(Ordering::Relaxed) == token
    }

    pub fn stage_full(self: &Arc<Self>, id: WallId) {
        let this = Arc::clone(self);
        tokio::spawn(async move {
            let _ = this.stage_one(id).await;
        });
    }

    pub async fn stage_one(&self, id: WallId) -> Result<(), UserError> {
        let item = self.item(&id)?;
        let _ = cache::download_full(&self.root.staging(), &self.net, &id, &item.full).await?;
        cache::cap_staging(&self.root.staging());
        Ok(())
    }

    pub async fn apply<F>(&self, id: WallId, fit: FitMode, set: F) -> Result<Applied, UserError>
    where
        F: FnOnce(std::path::PathBuf, FitMode) -> Result<Applied, UserError>,
    {
        let item = self.item(&id)?;
        let path = if let Some(staged) = cache::find_full(&self.root.staging(), &id) {
            cache::promote(&staged, &self.root.wallpapers())?
        } else if let Some(existing) = cache::find_full(&self.root.wallpapers(), &id) {
            existing
        } else {
            cache::download_full(&self.root.wallpapers(), &self.net, &id, &item.full).await?
        };
        let applied = set(path.clone(), fit)?;
        let _guard = history::lock();
        let mut keep = history::load(&self.root).pinned();
        keep.push(path);
        cache::prune_wallpapers(&self.root.wallpapers(), &keep);
        let credit = item
            .credit
            .as_ref()
            .map(|credit| format!("{} · {}", credit.line, credit.licence));
        let mut recent = recent::load(&self.root);
        recent.add(item);
        let _ = recent::save(&self.root, &recent);
        self.net.activity().append(&activity::Entry::applied(
            sources::id_for_item(id.as_str()),
            id.as_str(),
            credit,
        ));
        Ok(applied)
    }

    /// `apply`, plus a snapshot of the desktop it replaces for undo and
    /// restore. A desktop Spiral cannot read is applied over without one.
    pub async fn apply_tracked(
        &self,
        id: WallId,
        fit: FitMode,
        desktop: &dyn Desktop,
    ) -> Result<Applied, UserError> {
        let root = self.root.clone();
        self.apply(id, fit, move |path, fit| {
            let _guard = history::lock();
            let before = desktop.capture().unwrap_or_default();
            let applied = desktop.set(path, fit)?;
            let mut stored = history::load(&root);
            stored.record(before, root.dir());
            let _ = history::save(&root, &stored);
            Ok(applied)
        })
        .await
    }

    pub async fn thumb(&self, id: &WallId, rendition: Rendition) -> Result<Vec<u8>, UserError> {
        if let Some(bytes) = cache::read_thumb(&self.root, id, rendition) {
            return Ok(bytes);
        }
        let item = self.item(id)?;
        cache::download_thumb(&self.root, &self.net, id, item.thumb(rendition), rendition).await
    }

    async fn fetch_search(&self, resolved: &ResolvedSearch) -> Result<SearchPage, UserError> {
        let stored = self.fetch_stored(resolved).await?;
        self.remember(&stored);
        if resolved.query.is_default_gallery() && resolved.query.page == 1 {
            let _ = cache::write_last_page(&self.root, &stored);
        }
        Ok(stored.public())
    }

    async fn fetch_stored(&self, resolved: &ResolvedSearch) -> Result<StoredPage, UserError> {
        sources::search(&self.sources, resolved, &self.net).await
    }

    fn remember(&self, page: &StoredPage) {
        let mut catalog = self.catalog.lock().expect("catalog");
        for item in &page.items {
            catalog.insert(item.id.clone(), item.clone());
        }
    }

    /// This session's search results first, then the recent row saved on
    /// disk, so an item set in an earlier launch can be set again.
    fn item(&self, id: &WallId) -> Result<StoredItem, UserError> {
        let known = self.catalog.lock().expect("catalog").get(id).cloned();
        known
            .or_else(|| recent::load(&self.root).find(id))
            .ok_or_else(UserError::unknown)
    }
}

async fn wait_search(
    mut rx: watch::Receiver<Option<Result<SearchPage, UserError>>>,
) -> Result<SearchPage, UserError> {
    let found = rx
        .wait_for(Option::is_some)
        .await
        .map_err(|_| UserError::bad())?
        .clone();
    found.unwrap_or_else(|| Err(UserError::bad()))
}

pub fn parse_thumb_request(uri: &tauri::http::Uri) -> Option<(WallId, Rendition)> {
    let path = uri.path().trim_start_matches('/');
    if path.contains('/') {
        return None;
    }
    let id = WallId::parse(path).ok()?;
    let rendition = uri.query().unwrap_or("").split('&').find_map(|pair| {
        let (key, value) = pair.split_once('=')?;
        (key == "r").then(|| Rendition::parse(value)).flatten()
    })?;
    Some((id, rendition))
}

pub fn thumb_response(bytes: Vec<u8>) -> tauri::http::Response<Vec<u8>> {
    let Ok(ext) = net::image_ext(&bytes) else {
        return empty_thumb();
    };
    tauri::http::Response::builder()
        .status(200)
        .header(tauri::http::header::CONTENT_TYPE, net::content_type(ext))
        .body(bytes)
        .expect("thumb response")
}

pub fn empty_thumb() -> tauri::http::Response<Vec<u8>> {
    tauri::http::Response::builder()
        .status(404)
        .body(Vec::new())
        .expect("thumb response")
}

#[cfg(test)]
mod tests {
    use super::*;
    use net::testing::Fixtures;
    use std::fs;

    struct Dir(Root);

    impl Drop for Dir {
        fn drop(&mut self) {
            if let Some(parent) = self.0.last_page().parent() {
                let _ = fs::remove_dir_all(parent);
            }
        }
    }

    fn scratch(name: &str) -> Dir {
        Dir(Root::at(net::testing::scratch(name)))
    }

    fn engine(
        dir: &Dir,
        bodies: Vec<(&'static str, Vec<u8>)>,
    ) -> (Arc<WallpaperEngine>, Arc<Fixtures>) {
        let fixtures = Fixtures::new(bodies);
        let engine = WallpaperEngine::with_transport(dir.0.clone(), fixtures.clone(), None);
        (engine, fixtures)
    }

    fn jpeg_engine(dir: &Dir) -> (Arc<WallpaperEngine>, Arc<Fixtures>) {
        engine(dir, vec![("https://", vec![0xFF, 0xD8, 0xFF, 0x00])])
    }

    fn seed(root: &Root, count: usize) {
        let items = (0..count)
            .map(|index| StoredItem {
                id: WallId::parse(&format!("w-{index}")).unwrap(),
                resolution: "1920x1080".into(),
                thumb_small: format!("https://th.wallhaven.cc/small/ab/{index}.jpg"),
                thumb_large: format!("https://th.wallhaven.cc/lg/ab/{index}.jpg"),
                full: format!("https://w.wallhaven.cc/full/ab/wallhaven-{index}.jpg"),
                title: None,
                credit: None,
            })
            .collect();
        cache::write_last_page(root, &StoredPage::new(1, 4, items)).unwrap();
    }

    #[test]
    fn a_seeded_last_page_returns_eight_items_without_a_network_call() {
        let dir = scratch("page");
        seed(&dir.0, 8);
        let (engine, fixtures) = engine(&dir, Vec::new());
        let page = engine.cached_first_page().expect("seeded page");
        assert_eq!(page.items.len(), 8);
        assert_eq!(page.items[0].id.as_str(), "w-0");
        assert_eq!(page.items[7].resolution, "1920x1080");
        assert_eq!(fixtures.hits(), 0);
        let json = serde_json::to_string(&page).unwrap();
        assert!(!json.contains("http"));
        assert!(!json.contains("wallhaven"));
        assert!(!json.contains("thumbSmall"));
        assert!(!dir.0.thumb_ledger().exists());
    }

    #[test]
    fn a_new_prefetch_invalidates_the_previous_token() {
        let dir = scratch("token");
        let (engine, _) = engine(&dir, Vec::new());
        let first = engine.begin_prefetch();
        let second = engine.begin_prefetch();
        assert!(!engine.prefetch_current(first));
        assert!(engine.prefetch_current(second));
    }

    #[tokio::test]
    async fn a_different_search_cancels_prefetch_and_does_not_read_the_cached_page_as_network() {
        let dir = scratch("cancel");
        seed(&dir.0, 8);
        let (engine, fixtures) = engine(&dir, Vec::new());
        assert_eq!(engine.cached_first_page().unwrap().items.len(), 8);
        assert_eq!(fixtures.hits(), 0);
        let token = engine.begin_prefetch();
        let err = engine
            .search(SearchParams {
                query: "cats".into(),
                categories: "111".into(),
                sorting: "relevance".into(),
                page: 1,
                ..Default::default()
            })
            .await
            .unwrap_err();
        assert_eq!(err.to_string(), "offline");
        assert!(!engine.prefetch_current(token));
        assert_eq!(fixtures.hits(), 1);
    }

    #[tokio::test]
    async fn staging_keeps_two_full_images_and_apply_reuses_the_file() {
        let dir = scratch("stage");
        seed(&dir.0, 3);
        let (engine, fixtures) = jpeg_engine(&dir);
        let page = engine.cached_first_page().unwrap();
        for item in &page.items {
            engine.stage_one(item.id.clone()).await.unwrap();
        }
        assert_eq!(fixtures.hits(), 3);
        let staged: Vec<_> = fs::read_dir(dir.0.staging())
            .unwrap()
            .flatten()
            .filter(|entry| entry.path().is_file())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(staged.len(), 2);
        fs::create_dir_all(dir.0.wallpapers()).unwrap();
        let outside = dir.0.last_page().parent().unwrap().join("outside.jpg");
        fs::write(&outside, b"outside").unwrap();
        let id = WallId::parse(staged[0].split('.').next().unwrap()).unwrap();
        let hits = fixtures.hits();
        let applied = engine
            .apply(id, FitMode::Fill, |path, _fit| {
                assert!(path.starts_with(dir.0.wallpapers()));
                assert!(path.is_file());
                Ok(Applied::here(2))
            })
            .await
            .unwrap();
        assert_eq!(applied, Applied::here(2));
        assert_eq!(fixtures.hits(), hits);
        assert!(outside.is_file());
        assert_eq!(fs::read(&outside).unwrap(), b"outside");
    }

    /// One screen whose picture is whatever was last set or restored.
    struct FakeDesktop(Mutex<history::Screen>);

    impl FakeDesktop {
        fn showing(path: &std::path::Path) -> Self {
            Self(Mutex::new(history::Screen {
                name: "Built-in Display".into(),
                index: 0,
                path: path.to_path_buf(),
                scaling: Some(3),
                clipping: Some(true),
                tiled: None,
            }))
        }

        fn path(&self) -> std::path::PathBuf {
            self.0.lock().unwrap().path.clone()
        }
    }

    impl Desktop for FakeDesktop {
        fn capture(&self) -> Result<Vec<history::Screen>, UserError> {
            Ok(vec![self.0.lock().unwrap().clone()])
        }

        fn set(&self, path: std::path::PathBuf, _fit: FitMode) -> Result<Applied, UserError> {
            let mut screen = self.0.lock().unwrap();
            screen.path = path;
            screen.scaling = Some(3);
            Ok(Applied::here(1))
        }

        fn restore(&self, screens: &[history::Screen]) -> Result<u32, UserError> {
            *self.0.lock().unwrap() = screens[0].clone();
            Ok(1)
        }
    }

    #[tokio::test]
    async fn undo_walks_back_through_applies_and_restore_puts_back_the_original() {
        let dir = scratch("undo");
        seed(&dir.0, 3);
        let pictures = scratch("pictures");
        let original = pictures.0.dir().join("beach.jpg");
        fs::write(&original, b"mine").unwrap();
        let desktop = FakeDesktop::showing(&original);
        let (engine, _) = jpeg_engine(&dir);
        engine.cached_first_page().unwrap();
        let first = WallId::parse("w-0").unwrap();
        let second = WallId::parse("w-1").unwrap();
        engine
            .apply_tracked(first.clone(), FitMode::Fill, &desktop)
            .await
            .unwrap();
        engine
            .apply_tracked(second.clone(), FitMode::Fill, &desktop)
            .await
            .unwrap();
        assert_eq!(desktop.path(), dir.0.wallpapers().join("w-1.jpg"));
        assert!(
            dir.0.wallpapers().join("w-0.jpg").is_file(),
            "a file undo may put back is pinned"
        );
        let view = history_view(&dir.0, &desktop);
        assert_eq!(view.undo, 2);
        assert_eq!(view.original.unwrap().name, "beach.jpg");

        let back = undo(&dir.0, &desktop).unwrap();
        assert_eq!(back.current, Some(first));
        assert_eq!(desktop.path(), dir.0.wallpapers().join("w-0.jpg"));

        let restored = restore_original(&dir.0, &desktop).unwrap();
        assert_eq!(restored.current, None);
        assert_eq!(desktop.path(), original);
        undo(&dir.0, &desktop).unwrap();
        assert_eq!(desktop.path(), dir.0.wallpapers().join("w-0.jpg"));

        fs::remove_file(&original).unwrap();
        let err = restore_original(&dir.0, &desktop).unwrap_err();
        assert_eq!(err.to_string(), "restore_missing:beach.jpg");
        assert_eq!(desktop.path(), dir.0.wallpapers().join("w-0.jpg"));
    }

    #[tokio::test]
    async fn undo_with_nothing_recorded_says_so() {
        let dir = scratch("empty-undo");
        let desktop = FakeDesktop::showing(std::path::Path::new("/nowhere.jpg"));
        assert_eq!(
            undo(&dir.0, &desktop).unwrap_err().to_string(),
            "nothing_to_undo"
        );
        assert_eq!(
            restore_original(&dir.0, &desktop).unwrap_err().to_string(),
            "no_original"
        );
    }

    #[tokio::test]
    async fn a_recent_item_from_an_earlier_launch_applies_and_downloads_again_if_evicted() {
        let dir = scratch("recent");
        seed(&dir.0, 3);
        let desktop = FakeDesktop::showing(std::path::Path::new("/nowhere.jpg"));
        let (engine, _) = jpeg_engine(&dir);
        engine.cached_first_page().unwrap();
        let id = WallId::parse("w-2").unwrap();
        engine
            .apply_tracked(id.clone(), FitMode::Fill, &desktop)
            .await
            .unwrap();
        assert_eq!(recent_items(&dir.0)[0].id, id);
        let mut recent = recent::load(&dir.0);
        recent.items[0].credit = Some(Credit {
            line: "Ansel".into(),
            licence: "CC0".into(),
            page: None,
        });
        recent::save(&dir.0, &recent).unwrap();

        fs::remove_file(dir.0.last_page()).unwrap();
        fs::remove_dir_all(dir.0.wallpapers()).unwrap();
        let (fresh, fixtures) = jpeg_engine(&dir);
        fresh
            .apply_tracked(id.clone(), FitMode::Fill, &desktop)
            .await
            .unwrap();
        assert_eq!(fixtures.hits(), 1);
        assert_eq!(desktop.path(), dir.0.wallpapers().join("w-2.jpg"));
        assert_eq!(fresh.activity(1)[0].credit.as_deref(), Some("Ansel · CC0"));
        assert!(fresh
            .apply_tracked(WallId::parse("w-9").unwrap(), FitMode::Fill, &desktop)
            .await
            .is_err());
    }

    #[tokio::test]
    async fn a_finished_search_asks_the_sources_that_failed_again() {
        let dir = scratch("partial");
        let (engine, fixtures) = engine(
            &dir,
            vec![(
                "https://images-api.nasa.gov/",
                sources::test_support::fixture("nasa_search.json"),
            )],
        );
        let params = SearchParams {
            query: "nebula".into(),
            categories: "111".into(),
            sorting: "relevance".into(),
            page: 1,
            source: Some("space".into()),
            ..Default::default()
        };
        // NASA answers; both ESA archives are offline.
        for hits in [3, 5] {
            let page = engine.search(params.clone()).await.unwrap();
            assert_eq!(page.unavailable, ["esa"]);
            assert_eq!(fixtures.hits(), hits);
        }
    }

    #[test]
    fn a_source_key_is_private_and_a_failed_removal_says_so() {
        let dir = scratch("keys");
        let (engine, _) = engine(&dir, Vec::new());
        let path = keys_path(&dir.0);
        engine.set_source_key("smithsonian", None).unwrap();
        engine
            .set_source_key("smithsonian", Some("a".repeat(40)))
            .unwrap();
        assert_eq!(read_keys(&dir.0).smithsonian, Some("a".repeat(40)));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        let err = engine.set_source_key("smithsonian", None).unwrap_err();
        assert_eq!(err.code(), "key_failed");
        assert!(engine.sources_info().iter().any(|info| info.keyed));
    }
}
