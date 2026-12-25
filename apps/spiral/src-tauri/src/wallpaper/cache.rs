use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::paths::{self, Root};

use super::model::{Rendition, StoredPage, UserError, WallId};
use super::net::{self, Net};

const THUMB_CAP: u64 = 200 * 1024 * 1024;
const STAGING_CAP: usize = 2;

#[derive(Default, Serialize, Deserialize)]
struct Ledger {
    files: BTreeMap<String, LedgerEntry>,
}

#[derive(Serialize, Deserialize)]
struct LedgerEntry {
    bytes: u64,
    touched: u64,
}

pub fn read_last_page(root: &Root) -> Option<StoredPage> {
    let bytes = fs::read(root.last_page()).ok()?;
    let page: StoredPage = serde_json::from_slice(&bytes).ok()?;
    if page.v != StoredPage::VERSION {
        return None;
    }
    Some(page)
}

pub fn write_last_page(root: &Root, page: &StoredPage) -> Result<(), UserError> {
    let bytes = serde_json::to_vec(page).map_err(|_| UserError::download())?;
    paths::write_atomic(&root.last_page(), &bytes).map_err(|_| UserError::download())
}

pub fn read_thumb(root: &Root, id: &WallId, rendition: Rendition) -> Option<Vec<u8>> {
    let path = find_named(&root.thumbs(), &thumb_stem(id, rendition))?;
    let bytes = fs::read(&path).ok()?;
    let name = path.file_name()?.to_str()?.to_string();
    note_thumb(root, &name, bytes.len() as u64);
    Some(bytes)
}

pub async fn download_thumb(
    root: &Root,
    net: &Net,
    id: &WallId,
    url: &str,
    rendition: Rendition,
) -> Result<Vec<u8>, UserError> {
    if let Some(bytes) = read_thumb(root, id, rendition) {
        return Ok(bytes);
    }
    let bytes = net.asset(url, "thumb", id.as_str()).await?;
    let ext = net::image_ext(&bytes)?;
    let name = format!("{}.{ext}", thumb_stem(id, rendition));
    write_bytes(&root.thumbs(), &name, &bytes)?;
    note_thumb(root, &name, bytes.len() as u64);
    Ok(bytes)
}

pub fn find_full(dir: &Path, id: &WallId) -> Option<PathBuf> {
    find_named(dir, id.as_str())
}

pub async fn download_full(
    dir: &Path,
    net: &Net,
    id: &WallId,
    url: &str,
) -> Result<PathBuf, UserError> {
    if let Some(path) = find_full(dir, id) {
        return Ok(path);
    }
    let bytes = net.asset(url, "download", id.as_str()).await?;
    let ext = net::image_ext(&bytes)?;
    let name = format!("{}.{ext}", id.as_str());
    write_bytes(dir, &name, &bytes)?;
    Ok(dir.join(name))
}

pub fn promote(src: &Path, dest_dir: &Path) -> Result<PathBuf, UserError> {
    let name = src.file_name().ok_or_else(UserError::bad)?;
    fs::create_dir_all(dest_dir).map_err(|_| UserError::download())?;
    let dest = dest_dir.join(name);
    if dest.is_file() {
        let _ = fs::remove_file(src);
        return Ok(dest);
    }
    match paths::replace_file(src, &dest) {
        Ok(()) => Ok(dest),
        Err(_) => {
            fs::copy(src, &dest).map_err(|_| UserError::download())?;
            let _ = fs::remove_file(src);
            Ok(dest)
        }
    }
}

/// Removes applied wallpapers nothing points at any more. `keep` is the file
/// just set plus every file undo history may put back.
pub fn prune_wallpapers(dir: &Path, keep: &[PathBuf]) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() || keep.iter().any(|kept| same_file(&path, kept)) || !inside(dir, &path)
        {
            continue;
        }
        let _ = fs::remove_file(path);
    }
}

pub fn cap_staging(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(PathBuf, SystemTime)> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if !path.is_file() || !inside(dir, &path) {
                return None;
            }
            let modified = entry.metadata().ok()?.modified().ok()?;
            Some((path, modified))
        })
        .collect();
    if files.len() <= STAGING_CAP {
        return;
    }
    files.sort_by_key(|(_, modified)| *modified);
    let extra = files.len() - STAGING_CAP;
    for (path, _) in files.into_iter().take(extra) {
        let _ = fs::remove_file(path);
    }
}

pub fn thumb_cache_size(root: &Root) -> u64 {
    let Ok(entries) = fs::read_dir(root.thumbs()) else {
        return 0;
    };
    entries
        .flatten()
        .filter_map(|entry| entry.metadata().ok())
        .filter(|meta| meta.is_file())
        .map(|meta| meta.len())
        .sum()
}

pub fn clear_thumbs(root: &Root) -> Result<(), UserError> {
    let dir = root.thumbs();
    if !dir.is_dir() {
        return Ok(());
    }
    let entries = fs::read_dir(&dir).map_err(|_| UserError::new("cache_failed"))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() && inside(&dir, &path) {
            fs::remove_file(&path).map_err(|_| UserError::new("cache_failed"))?;
        }
    }
    Ok(())
}

fn thumb_stem(id: &WallId, rendition: Rendition) -> String {
    format!("{}.{}", id.as_str(), rendition.file_mark())
}

fn find_named(dir: &Path, stem: &str) -> Option<PathBuf> {
    ["jpg", "png", "webp"]
        .into_iter()
        .map(|ext| dir.join(format!("{stem}.{ext}")))
        .find(|path| path.is_file())
}

/// Whole or not at all, but not synced to disk: everything written here can be
/// fetched again.
pub fn write_bytes(dir: &Path, name: &str, bytes: &[u8]) -> Result<(), UserError> {
    fs::create_dir_all(dir).map_err(|_| UserError::download())?;
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let tmp = dir.join(format!(
        "{name}.{}.part",
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    fs::write(&tmp, bytes)
        .and_then(|()| paths::replace_file(&tmp, &dir.join(name)))
        .map_err(|_| {
            let _ = fs::remove_file(&tmp);
            UserError::download()
        })
}

fn note_thumb(root: &Root, name: &str, bytes: u64) {
    static LEDGER: Mutex<()> = Mutex::new(());
    let _guard = LEDGER
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut ledger = load_ledger(root);
    ledger.files.insert(
        name.to_string(),
        LedgerEntry {
            bytes,
            touched: now_ms(),
        },
    );
    enforce_cap(root, &mut ledger);
    if let Ok(bytes) = serde_json::to_vec(&ledger) {
        let _ = write_bytes(&root.thumbs(), "ledger.json", &bytes);
    }
}

fn load_ledger(root: &Root) -> Ledger {
    fs::read(root.thumb_ledger())
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn enforce_cap(root: &Root, ledger: &mut Ledger) {
    let mut total: u64 = ledger.files.values().map(|entry| entry.bytes).sum();
    if total <= THUMB_CAP {
        return;
    }
    let mut order: Vec<(String, u64)> = ledger
        .files
        .iter()
        .map(|(name, entry)| (name.clone(), entry.touched))
        .collect();
    order.sort_by_key(|(_, touched)| *touched);
    for (name, _) in order {
        if total <= THUMB_CAP {
            break;
        }
        let Some(entry) = ledger.files.remove(&name) else {
            continue;
        };
        let path = root.thumbs().join(&name);
        if inside(&root.thumbs(), &path) {
            let _ = fs::remove_file(path);
        }
        total = total.saturating_sub(entry.bytes);
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or(0)
}

fn same_file(left: &Path, right: &Path) -> bool {
    match (left.canonicalize(), right.canonicalize()) {
        (Ok(left), Ok(right)) => left == right,
        _ => left == right,
    }
}

fn inside(dir: &Path, path: &Path) -> bool {
    let Ok(dir) = dir.canonicalize() else {
        return false;
    };
    let Ok(path) = path.canonicalize() else {
        return false;
    };
    path.parent() == Some(dir.as_path())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wallpaper::net::testing::scratch;

    #[test]
    fn prune_removes_other_wallpapers_and_leaves_a_file_outside_the_directory() {
        let root = Root::at(scratch("prune"));
        fs::create_dir_all(root.wallpapers()).unwrap();
        let keep = root.wallpapers().join("w-keep.jpg");
        fs::write(&keep, b"keep").unwrap();
        fs::write(root.wallpapers().join("w-old.jpg"), b"old").unwrap();
        let pinned = root.wallpapers().join("w-undo.jpg");
        fs::write(&pinned, b"undo").unwrap();
        let outside = root.staging();
        fs::create_dir_all(&outside).unwrap();
        let outside_file = outside.join("w-keep.jpg");
        fs::write(&outside_file, b"outside").unwrap();

        prune_wallpapers(&root.wallpapers(), &[keep.clone(), pinned.clone()]);

        assert!(keep.is_file());
        assert!(pinned.is_file());
        assert!(!root.wallpapers().join("w-old.jpg").exists());
        assert_eq!(fs::read(&outside_file).unwrap(), b"outside");
        let _ = fs::remove_dir_all(root.dir());
    }

    #[test]
    fn thumbnails_written_at_once_are_all_in_the_ledger() {
        let root = Root::at(scratch("ledger"));
        std::thread::scope(|scope| {
            for n in 0..24 {
                let root = &root;
                scope.spawn(move || {
                    let name = format!("w-{n}.sm.jpg");
                    write_bytes(&root.thumbs(), &name, b"thumb").unwrap();
                    note_thumb(root, &name, 5);
                });
            }
        });
        assert_eq!(load_ledger(&root).files.len(), 24);
        let _ = fs::remove_dir_all(root.dir());
    }

    #[test]
    fn two_downloads_of_one_file_both_succeed() {
        let dir = scratch("same-file");
        let start = std::sync::Barrier::new(8);
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    for _ in 0..50 {
                        start.wait();
                        write_bytes(&dir, "w-a.sm.jpg", b"thumb").unwrap();
                    }
                });
            }
        });
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        let _ = fs::remove_dir_all(dir);
    }
}
