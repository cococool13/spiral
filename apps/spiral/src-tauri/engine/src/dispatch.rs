use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use resume_core::engine_run::{rewrite_wording, ProviderKey, Rewritten, WordingJob};
use resume_core::model::ResumeDoc;
use resume_core::model_host::ModelHost;
use resume_core::settings::{self, EngineSettings};
use resume_core::store::{Store, StoredDoc};
use resume_core::{ats, build, intake, local, parse_text, templates, thumbs};
use resume_proto::{Call, Event, UserError};
use serde_json::{json, Value};

pub trait Events {
    fn emit(&mut self, id: u64, event: Event);
}

pub struct Session {
    root: PathBuf,
    host: ModelHost,
    runtime: tokio::runtime::Runtime,
    cancelled: Arc<AtomicBool>,
}

struct BuildSpec<'a> {
    look: &'a str,
    accent: &'a str,
    aim: &'a str,
    tighten: bool,
}

impl Session {
    pub fn open(root: &Path) -> Self {
        local::clear_partials(root);
        // Older versions kept every built file here.
        let _ = std::fs::remove_dir_all(root.join("cache/build"));
        Self {
            root: root.to_path_buf(),
            host: ModelHost::default(),
            runtime: tokio::runtime::Runtime::new().expect("the resume engine runtime starts"),
            cancelled: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn watch(&mut self, cancel: Arc<AtomicBool>) {
        self.cancelled = cancel;
    }

    pub fn handle(
        &mut self,
        id: u64,
        licensed: bool,
        call: Call,
        host: &mut (impl ProviderKey + Events),
    ) -> Result<Value, UserError> {
        if call.needs_license() && !licensed {
            return Err(UserError::new(
                "Spiral needs a license before this can run.",
            ));
        }
        let result = match call {
            Call::ImportFile { path } => {
                let (doc, text) =
                    intake::import_with_text(Path::new(&path)).map_err(UserError::new)?;
                let mut value =
                    serde_json::to_value(doc).map_err(|err| UserError::new(err.to_string()))?;
                if let Some(object) = value.as_object_mut() {
                    object.insert("source".into(), Value::String(text));
                }
                Ok(value)
            }
            Call::ParseText { text } => Ok(serde_json::to_value(parse_text::parse_text(&text))
                .map_err(|err| UserError::new(err.to_string()))?),
            Call::Preview { doc, look, accent } => self.preview(doc, &look, &accent),
            Call::Thumbnails { doc, accent } => self.thumbnails(doc, &accent),
            Call::Check { doc, text } => {
                let doc = doc_from(doc)?;
                let findings = ats::check(&text, &doc, &[]);
                Ok(json!({ "findings": findings }))
            }
            Call::ReviewWording { doc } => review(doc),
            Call::ExportBoth {
                doc,
                look,
                accent,
                aim,
                tighten,
                dir,
                replace,
            } => self.export_both(
                id,
                doc,
                BuildSpec {
                    look: &look,
                    accent: &accent,
                    aim: &aim,
                    tighten,
                },
                Path::new(&dir),
                replace,
                host,
            ),
            Call::SaveDocument { stored } => {
                let stored: StoredDoc = serde_json::from_value(stored)
                    .map_err(|_| UserError::new("That resume could not be saved."))?;
                Store::new(self.root.clone())
                    .save(&stored)
                    .map_err(|err| UserError::new(format!("Could not save the resume: {err}.")))?;
                Ok(json!({ "saved": true }))
            }
            Call::LoadDocument {} => {
                let stored = Store::new(self.root.clone()).load().map_err(|err| {
                    UserError::new(format!(
                        "Could not read the saved resume: {err}. The file was left in place."
                    ))
                })?;
                Ok(json!({ "stored": stored }))
            }
            Call::EngineInfo {} => self.engine_info(host),
            Call::SaveEngine {
                provider,
                model,
                base_url,
                offline_model,
                rules_only,
            } => self.save_engine(provider, model, base_url, offline_model, rules_only, host),
            Call::OfflineModels {} => {
                let chosen = settings::load(&self.root).offline_model;
                Ok(serde_json::to_value(local::status(&self.root, &chosen))
                    .map_err(|err| UserError::new(err.to_string()))?)
            }
            Call::DownloadModel { id: model } => self.download(id, model, host),
            Call::RemoveModel { id } => {
                local::remove(&self.root, &id).map_err(UserError::new)?;
                let chosen = settings::load(&self.root).offline_model;
                Ok(serde_json::to_value(local::status(&self.root, &chosen))
                    .map_err(|err| UserError::new(err.to_string()))?)
            }
            Call::ListAccents {} => Ok(json!(resume_core::accent::ACCENTS
                .iter()
                .map(|(id, hex)| json!({ "id": id, "hex": format!("#{hex}") }))
                .collect::<Vec<_>>())),
        };
        if self.cancelled.load(Ordering::SeqCst) {
            self.host.stop();
            return Err(UserError::new("Cancelled."));
        }
        result
    }

    fn preview(&self, doc: Value, look: &str, accent: &str) -> Result<Value, UserError> {
        let doc = doc_from(doc)?;
        let template = templates::find(look)
            .ok_or_else(|| UserError::new("That style is no longer available."))?;
        let pages = templates::to_svg_pages(template, &doc, accent).map_err(UserError::new)?;
        let stamp = stamp(&doc, look, accent);
        let mut paths = Vec::new();
        for (index, page) in pages.iter().enumerate() {
            let name = format!("cache/preview/{stamp}-p{}.svg", index + 1);
            write_cache(&self.root, &name, page.as_bytes())?;
            paths.push(name);
        }
        prune_previews(&self.root, &paths, false);
        Ok(json!({ "pages": paths }))
    }

    fn thumbnails(&self, doc: Value, accent: &str) -> Result<Value, UserError> {
        let doc = doc_from(doc)?;
        let mut files = Vec::new();
        let mut thumbs = Vec::new();
        for (index, card) in thumbs::render_all_thumbnails(&doc, accent)
            .into_iter()
            .enumerate()
        {
            let file = if card.svg.is_empty() {
                String::new()
            } else {
                let name = format!(
                    "cache/preview/{THUMB}{}-{index}.svg",
                    stamp(&doc, &card.id, accent)
                );
                write_cache(&self.root, &name, card.svg.as_bytes())?;
                files.push(name.clone());
                name
            };
            thumbs.push(json!({
                "id": card.id,
                "name": card.name,
                "file": file,
                "error": card.error,
            }));
        }
        prune_previews(&self.root, &files, true);
        Ok(json!({ "thumbs": thumbs }))
    }

    /// The wording pass. Every model rewrite goes through the fact gate
    /// (`resume_core::gate`) inside `rewrite_wording`; what comes back is the
    /// document every file is built from. Progress is reported inside `span`.
    fn rewrite(
        &mut self,
        id: u64,
        doc: ResumeDoc,
        aim: &str,
        tighten: bool,
        span: (u32, u32),
        host: &mut (impl ProviderKey + Events),
    ) -> Result<Rewritten, UserError> {
        let stored = settings::load(&self.root);
        let provider = resume_core::provider::Provider::parse(&stored.provider, &stored.base_url)
            .map_err(UserError::new)?;
        let key = if tighten && !stored.rules_only && provider.needs_key() {
            host.key(provider.id()).map_err(UserError::new)?
        } else {
            None
        };
        let cancel = Arc::clone(&self.cancelled);
        let rewritten = {
            let mut report = |step: resume_core::build::Progress| {
                emit_progress(host, id, within(span, step.percent));
            };
            self.runtime
                .block_on(finish_or_cancel(
                    rewrite_wording(WordingJob {
                        root: &self.root,
                        stored: &stored,
                        provider: &provider,
                        doc,
                        aim,
                        tighten,
                        key,
                        host: &mut self.host,
                        on_progress: &mut report,
                    }),
                    cancel,
                ))
                .map_err(UserError::new)?
        };
        if self.cancelled.load(Ordering::SeqCst) {
            return Err(UserError::new("Cancelled."));
        }
        Ok(rewritten)
    }

    /// One export, both formats. The wording pass runs once, so the PDF and
    /// the Word file carry the same words, then both files are written into
    /// `dir` as `<Name> Resume.pdf` and `.docx`. Existing files are never
    /// replaced unless `replace` is set: the first answer lists them instead,
    /// before anything is built.
    fn export_both(
        &mut self,
        id: u64,
        doc: Value,
        spec: BuildSpec<'_>,
        dir: &Path,
        replace: bool,
        host: &mut (impl ProviderKey + Events),
    ) -> Result<Value, UserError> {
        let BuildSpec {
            look,
            accent,
            aim,
            tighten,
        } = spec;
        let doc = doc_from(doc)?;
        let template = templates::find(look)
            .ok_or_else(|| UserError::new("That style is no longer available."))?;
        if !dir.is_dir() {
            return Err(UserError::new(
                "That folder is no longer there. Export again and choose another folder.",
            ));
        }
        let stem = build::export_stem(&doc);
        let formats = [build::Format::Pdf, build::Format::Docx];
        let targets: Vec<PathBuf> = formats
            .iter()
            .map(|format| dir.join(format!("{stem}.{}", format.extension())))
            .collect();
        let taken: Vec<String> = targets
            .iter()
            .filter(|path| path.exists())
            .filter_map(|path| path.file_name().map(|n| n.to_string_lossy().into_owned()))
            .collect();
        if !taken.is_empty() && !replace {
            return Ok(json!({ "conflict": taken, "dir": dir.display().to_string() }));
        }

        let rewritten = self.rewrite(id, doc, aim, tighten, (0, 40), host)?;
        let tighten_rules = tighten && !(rewritten.used_model && rewritten.parsed);
        let mut built = Vec::new();
        for (index, format) in formats.into_iter().enumerate() {
            let span = if index == 0 { (40, 70) } else { (70, 100) };
            let file = build::build(
                &rewritten.doc,
                template,
                format,
                accent,
                tighten_rules,
                |step| emit_progress(host, id, within(span, step.percent)),
            )
            .map_err(UserError::new)?;
            if self.cancelled.load(Ordering::SeqCst) {
                return Err(UserError::new("Cancelled."));
            }
            built.push(file);
        }

        // Both files land, or neither.
        let parts: Vec<PathBuf> = targets.iter().map(|path| beside(path, "part")).collect();
        for (part, file) in parts.iter().zip(&built) {
            if let Err(err) = std::fs::write(part, &file.bytes) {
                for part in &parts {
                    let _ = std::fs::remove_file(part);
                }
                return Err(UserError::new(format!(
                    "Could not write into {}: {err}. Check the folder lets you save files, then export again.",
                    dir.display()
                )));
            }
        }
        if let Err(message) = move_into_place(&parts, &targets) {
            for part in &parts {
                let _ = std::fs::remove_file(part);
            }
            return Err(UserError::new(message));
        }

        let mut notes = rewritten.notes;
        for file in built {
            for note in file.notes {
                if !notes.contains(&note) {
                    notes.push(note);
                }
            }
        }
        Ok(json!({
            "files": targets.iter().map(|path| path.display().to_string()).collect::<Vec<_>>(),
            "dir": dir.display().to_string(),
            "engine": rewritten.engine,
            "notes": notes,
        }))
    }

    fn engine_info(&self, keys: &mut impl ProviderKey) -> Result<Value, UserError> {
        let stored = settings::load(&self.root);
        let provider = resume_core::provider::Provider::parse(&stored.provider, &stored.base_url)
            .map_err(UserError::new)?;
        let has_key = if provider.needs_key() {
            keys.key(provider.id()).map_err(UserError::new)?.is_some()
        } else {
            false
        };
        let ready = if stored.provider == "local" {
            local::chosen(&self.root, &stored.offline_model).is_some()
        } else {
            has_key
        };
        Ok(json!({
            "provider": stored.provider,
            "model": stored.model,
            "baseUrl": stored.base_url,
            "hasKey": has_key,
            "host": provider.host(),
            "keyUrl": provider.key_url(),
            "needsSetup": !stored.setup_done && !ready,
            "rulesOnly": stored.rules_only,
        }))
    }

    fn save_engine(
        &self,
        provider: String,
        model: String,
        base_url: String,
        offline_model: String,
        rules_only: bool,
        keys: &mut impl ProviderKey,
    ) -> Result<Value, UserError> {
        let previous = settings::load(&self.root);
        let settings = if rules_only {
            EngineSettings {
                setup_done: true,
                rules_only: true,
                ..previous
            }
        } else {
            let chosen = resume_core::provider::Provider::parse(&provider, &base_url)
                .map_err(UserError::new)?;
            let model = match model.trim() {
                "" => chosen.default_model(),
                model => model,
            };
            EngineSettings {
                model: model.to_string(),
                provider,
                base_url,
                offline_model: if offline_model.is_empty() {
                    previous.offline_model
                } else {
                    offline_model
                },
                setup_done: true,
                rules_only: false,
            }
        };
        settings::save(&self.root, &settings)
            .map_err(|err| UserError::new(format!("Could not save these settings: {err}.")))?;
        self.engine_info(keys)
    }

    fn download(
        &mut self,
        request: u64,
        id: String,
        host: &mut impl Events,
    ) -> Result<Value, UserError> {
        let entry = local::find(&id).ok_or_else(|| {
            UserError::new(
                "This build does not offer that model. Use your own API key, or the free rule-based pass.",
            )
        })?;
        let cancel = Arc::clone(&self.cancelled);
        let fetched = self.runtime.block_on(finish_or_cancel(
            local::download(&self.root, &entry, |step| {
                emit_progress(host, request, u32::from(step.percent));
            }),
            cancel,
        ));
        fetched.map_err(UserError::new)?;
        if self.cancelled.load(Ordering::SeqCst) {
            return Err(UserError::new("Cancelled."));
        }
        let mut stored = settings::load(&self.root);
        mark_model_installed(&mut stored, &entry.id);
        settings::save(&self.root, &stored).map_err(|err| {
            UserError::new(format!(
                "The model installed, but the choice could not be saved: {err}."
            ))
        })?;
        serde_json::to_value(local::status(&self.root, &stored.offline_model))
            .map_err(|err| UserError::new(err.to_string()))
    }
}

/// `percent` of a step, placed inside the `span` of the whole job.
fn within(span: (u32, u32), percent: u8) -> u32 {
    let (from, to) = span;
    from + (to.saturating_sub(from) * u32::from(percent.min(100))) / 100
}

fn emit_progress(host: &mut impl Events, id: u64, done: u32) {
    host.emit(id, Event::Progress { done, total: 100 });
}

/// `<file name>.<suffix>` in the same folder, so a rename stays on one disk.
fn beside(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{suffix}"));
    path.with_file_name(name)
}

/// Moves every part onto its target, or leaves every target as it was. The
/// files being replaced are set aside first, so one that is locked is found
/// before anything has changed.
fn move_into_place(parts: &[PathBuf], targets: &[PathBuf]) -> Result<(), String> {
    let old = format!("{}.old", std::process::id());
    let mut set_aside = Vec::new();
    let mut placed = Vec::new();
    let mut step = || {
        for target in targets.iter().filter(|target| target.exists()) {
            if !target.is_file() {
                return Err((target, "a folder has that name".to_string()));
            }
            let kept = beside(target, &old);
            std::fs::rename(target, &kept).map_err(|err| (target, err.to_string()))?;
            set_aside.push((kept, target));
        }
        for (part, target) in parts.iter().zip(targets) {
            std::fs::rename(part, target).map_err(|err| (target, err.to_string()))?;
            placed.push(target);
        }
        Ok(())
    };
    let moved = step();
    let Err((target, why)) = moved else {
        for (kept, _) in &set_aside {
            let _ = std::fs::remove_file(kept);
        }
        return Ok(());
    };
    for target in placed {
        let _ = std::fs::remove_file(target);
    }
    let mut message = format!(
        "Could not save {}: {why}. Nothing was replaced. Close the file if it is open, then export again.",
        target.display()
    );
    for (kept, target) in set_aside {
        if std::fs::rename(&kept, target).is_err() {
            message = format!(
                "Could not finish the export. Your earlier {} is now at {}.",
                target.display(),
                kept.display()
            );
        }
    }
    Err(message)
}

fn review(doc: Value) -> Result<Value, UserError> {
    let doc = doc_from(doc)?;
    let mut out = Vec::new();
    for role in doc.roles() {
        for bullet in &role.bullets {
            if bullet.text.trim().is_empty() {
                continue;
            }
            let result = resume_core::tighten::tighten_bullet(&bullet.text, role.end.present);
            if result.text != bullet.text || !result.notes.is_empty() {
                out.push(json!({
                    "bulletId": bullet.id,
                    "tightened": result.text,
                    "notes": result.notes,
                }));
            }
        }
    }
    Ok(json!(out))
}

fn doc_from(value: Value) -> Result<ResumeDoc, UserError> {
    serde_json::from_value(value).map_err(|_| UserError::new("That resume could not be read."))
}

fn stamp(doc: &ResumeDoc, look: &str, accent: &str) -> String {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    serde_json::to_string(doc)
        .unwrap_or_default()
        .hash(&mut hasher);
    look.hash(&mut hasher);
    accent.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

fn mark_model_installed(stored: &mut EngineSettings, id: &str) {
    stored.offline_model = id.to_string();
    stored.setup_done = true;
    stored.rules_only = false;
}

async fn finish_or_cancel<T>(
    work: impl std::future::Future<Output = Result<T, String>>,
    cancel: Arc<AtomicBool>,
) -> Result<T, String> {
    tokio::select! {
        result = work => result,
        _ = watch_cancel(cancel) => Err("Cancelled.".to_string()),
    }
}

async fn watch_cancel(flag: Arc<AtomicBool>) {
    loop {
        if flag.load(Ordering::SeqCst) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

fn write_cache(root: &Path, relative: &str, bytes: &[u8]) -> Result<(), UserError> {
    resume_proto::cache_relative(relative)?;
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|err| UserError::new(format!("Could not create the cache: {err}.")))?;
    }
    std::fs::write(path, bytes)
        .map_err(|err| UserError::new(format!("Could not write the preview: {err}.")))
}

const THUMB: &str = "thumb-";

/// The window may still be loading the set before this one.
const PREVIEW_GRACE: Duration = Duration::from_secs(60);

/// Drops the pages, or the thumbnails, of earlier versions of the resume.
fn prune_previews(root: &Path, keep: &[String], thumbs: bool) {
    let folder = "cache/preview";
    let Ok(entries) = std::fs::read_dir(root.join(folder)) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with(THUMB) != thumbs || keep.contains(&format!("{folder}/{name}")) {
            continue;
        }
        let old = entry
            .metadata()
            .and_then(|meta| meta.modified())
            .is_ok_and(|at| at.elapsed().is_ok_and(|age| age > PREVIEW_GRACE));
        if old {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use resume_core::engine_run::ProviderKey;

    struct Silent;

    impl ProviderKey for Silent {
        fn key(&mut self, _provider: &str) -> Result<Option<String>, String> {
            Ok(None)
        }
    }

    impl Events for Silent {
        fn emit(&mut self, _id: u64, _event: Event) {}
    }

    #[test]
    fn preview_names_change_when_the_accent_or_template_changes() {
        let doc = ResumeDoc::default();
        assert_ne!(stamp(&doc, "column", "ink"), stamp(&doc, "column", "pine"));
        assert_ne!(stamp(&doc, "column", "ink"), stamp(&doc, "classic", "ink"));
    }

    #[test]
    fn rules_only_keeps_the_saved_provider() {
        let folder = tempfile::tempdir().unwrap();
        let dir = folder.path();
        let mut session = Session::open(dir);
        let mut host = Silent;
        session
            .handle(
                1,
                true,
                Call::SaveEngine {
                    provider: "openai".into(),
                    model: "gpt".into(),
                    base_url: String::new(),
                    offline_model: String::new(),
                    rules_only: false,
                },
                &mut host,
            )
            .unwrap();
        let info = session
            .handle(
                2,
                true,
                Call::SaveEngine {
                    provider: "anthropic".into(),
                    model: String::new(),
                    base_url: String::new(),
                    offline_model: String::new(),
                    rules_only: true,
                },
                &mut host,
            )
            .unwrap();
        assert_eq!(info["provider"], "openai");
        assert_eq!(info["model"], "gpt");
        assert_eq!(info["rulesOnly"], true);
        let shown = session
            .handle(3, true, Call::EngineInfo {}, &mut host)
            .unwrap();
        assert_eq!(info, shown, "the settings screen shows this reply");
        assert_eq!(info["host"], "api.openai.com");
        let loaded = settings::load(dir);
        assert!(loaded.rules_only);
        assert_eq!(loaded.provider, "openai");
        session
            .handle(
                3,
                true,
                Call::SaveEngine {
                    provider: "local".into(),
                    model: String::new(),
                    base_url: String::new(),
                    offline_model: "qwen3.5-4b".into(),
                    rules_only: false,
                },
                &mut host,
            )
            .unwrap();
        let chosen = settings::load(dir);
        assert!(!chosen.rules_only);
        assert_eq!(chosen.offline_model, "qwen3.5-4b");
    }

    #[test]
    fn installing_a_model_clears_rules_only() {
        let mut stored = EngineSettings {
            provider: "local".into(),
            model: String::new(),
            base_url: String::new(),
            offline_model: String::new(),
            setup_done: false,
            rules_only: true,
        };
        mark_model_installed(&mut stored, "qwen3.5-4b");
        assert!(!stored.rules_only);
        assert!(stored.setup_done);
        assert_eq!(stored.offline_model, "qwen3.5-4b");
    }

    #[tokio::test]
    async fn cancel_ends_a_download_that_has_not_finished() {
        let flag = Arc::new(AtomicBool::new(true));
        let err = finish_or_cancel(std::future::pending::<Result<(), String>>(), flag)
            .await
            .unwrap_err();
        assert_eq!(err, "Cancelled.");
    }

    fn file_names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_failed_export_puts_back_the_file_it_had_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let targets = [dir.path().join("a.pdf"), dir.path().join("a.docx")];
        let parts = targets.each_ref().map(|path| beside(path, "part"));
        std::fs::write(&targets[0], b"old pdf").unwrap();
        std::fs::write(&targets[1], b"old docx").unwrap();
        std::fs::write(&parts[0], b"new pdf").unwrap();

        let err = move_into_place(&parts, &targets).unwrap_err();
        assert!(err.contains("Nothing was replaced"), "{err}");
        assert_eq!(std::fs::read(&targets[0]).unwrap(), b"old pdf");
        assert_eq!(std::fs::read(&targets[1]).unwrap(), b"old docx");
        assert_eq!(file_names(dir.path()), ["a.docx", "a.pdf"]);
    }

    #[test]
    fn an_export_that_cannot_replace_one_file_replaces_neither() {
        let root = tempfile::tempdir().unwrap();
        let out = root.path().join("out");
        let folder = out.join("Ada Lovelace Resume.docx");
        std::fs::create_dir_all(folder.join("inside")).unwrap();
        let pdf = out.join("Ada Lovelace Resume.pdf");
        std::fs::write(&pdf, b"mine").unwrap();
        Session::open(root.path())
            .handle(1, true, export_call(&out, true), &mut Silent)
            .unwrap_err();
        assert_eq!(std::fs::read(&pdf).unwrap(), b"mine");
        assert_eq!(
            file_names(&out),
            ["Ada Lovelace Resume.docx", "Ada Lovelace Resume.pdf"]
        );
    }

    #[test]
    fn a_new_preview_removes_old_pages_and_leaves_the_thumbnails() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("cache/preview");
        std::fs::create_dir_all(&folder).unwrap();
        for (name, age) in [
            ("old-p1.svg", 600),
            ("new-p1.svg", 1),
            ("thumb-old-0.svg", 600),
        ] {
            let file = std::fs::File::create(folder.join(name)).unwrap();
            file.set_modified(std::time::SystemTime::now() - Duration::from_secs(age))
                .unwrap();
        }
        let mut doc = ResumeDoc::default();
        doc.contact.name = "Ada".into();
        let shown = Session::open(root.path())
            .handle(
                1,
                true,
                Call::Preview {
                    doc: serde_json::to_value(doc).unwrap(),
                    look: "column".into(),
                    accent: String::new(),
                },
                &mut Silent,
            )
            .unwrap();
        for page in shown["pages"].as_array().unwrap() {
            assert!(root.path().join(page.as_str().unwrap()).is_file());
        }
        assert!(!folder.join("old-p1.svg").exists());
        assert!(folder.join("new-p1.svg").exists());
        assert!(folder.join("thumb-old-0.svg").exists());
    }

    fn export_call(dir: &Path, replace: bool) -> Call {
        let mut doc = ResumeDoc::default();
        doc.contact.name = "Ada Lovelace".into();
        Call::ExportBoth {
            doc: serde_json::to_value(doc).unwrap(),
            look: "column".into(),
            accent: "ink".into(),
            aim: String::new(),
            tighten: false,
            dir: dir.display().to_string(),
            replace,
        }
    }

    #[test]
    fn one_export_writes_both_formats_and_never_overwrites_without_asking() {
        let root = std::env::temp_dir().join(format!("spiral-both-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let out = root.join("out");
        std::fs::create_dir_all(&out).unwrap();
        let mut host = Silent;
        let mut session = Session::open(&root);

        let done = session
            .handle(1, true, export_call(&out, false), &mut host)
            .unwrap();
        let pdf = out.join("Ada Lovelace Resume.pdf");
        let docx = out.join("Ada Lovelace Resume.docx");
        assert_eq!(done["files"][0], pdf.display().to_string());
        assert_eq!(done["files"][1], docx.display().to_string());
        assert!(std::fs::read(&pdf).unwrap().starts_with(b"%PDF"));
        assert!(std::fs::read(&docx).unwrap().starts_with(b"PK"));

        std::fs::write(&pdf, b"mine").unwrap();
        let asked = session
            .handle(2, true, export_call(&out, false), &mut host)
            .unwrap();
        assert_eq!(asked["conflict"][0], "Ada Lovelace Resume.pdf");
        assert_eq!(asked["conflict"][1], "Ada Lovelace Resume.docx");
        assert_eq!(std::fs::read(&pdf).unwrap(), b"mine");

        session
            .handle(3, true, export_call(&out, true), &mut host)
            .unwrap();
        assert!(std::fs::read(&pdf).unwrap().starts_with(b"%PDF"));
        let leftovers: Vec<_> = std::fs::read_dir(&out)
            .unwrap()
            .flatten()
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(".part"))
            .collect();
        assert!(leftovers.is_empty());

        let err = session
            .handle(4, true, export_call(&root.join("gone"), false), &mut host)
            .unwrap_err();
        assert!(format!("{err:?}").contains("no longer there"));
        assert!(session
            .handle(5, false, export_call(&out, true), &mut host)
            .is_err());
        let _ = std::fs::remove_dir_all(root);
    }
}
