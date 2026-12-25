//! Where the resume lives between launches: one JSON file, in one folder, on
//! this machine. Nothing here talks to the network.
//!
//! `save` writes to a temporary file and renames it, so a crash mid-write
//! leaves the previous document intact rather than a half-file. A file that
//! will not parse is an error, and it is left in place.

use crate::model::ResumeDoc;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

const FILE: &str = "resume.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredDoc {
    pub doc: ResumeDoc,
    pub saved_at: String,
    /// The template id chosen on the Style screen, or empty before one is.
    /// `default` here and below keeps older saved files loading.
    #[serde(default)]
    pub template: String,
    /// "pdf" or "docx", or empty before the Format step is reached.
    #[serde(default)]
    pub format: String,
    /// The accent name, resolved through a closed set before it is ever used.
    #[serde(default)]
    pub accent: String,
    /// Whether wording is tightened at build time. Off unless turned on: a
    /// style change restyles the page and leaves the sentences as written.
    #[serde(default)]
    pub tighten: bool,
}

pub struct Store {
    root: PathBuf,
}

impl Store {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    fn file(&self) -> PathBuf {
        self.root.join(FILE)
    }

    fn temp(&self) -> PathBuf {
        self.root.join("resume.json.tmp")
    }

    pub fn save(&self, stored: &StoredDoc) -> io::Result<()> {
        fs::create_dir_all(&self.root)?;
        let json = serde_json::to_vec_pretty(stored)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let temp = self.temp();
        {
            let mut file = File::create(&temp)?;
            file.write_all(&json)?;
            file.sync_all()?;
        }
        fs::rename(&temp, self.file())
    }

    pub fn load(&self) -> io::Result<Option<StoredDoc>> {
        if let Some(stored) = Self::read_doc(&self.file())? {
            return Ok(Some(stored));
        }
        let stored = Self::read_doc(&self.temp())?;
        if stored.is_some() {
            fs::rename(self.temp(), self.file())?;
        }
        Ok(stored)
    }

    fn read_doc(path: &Path) -> io::Result<Option<StoredDoc>> {
        match fs::read(path) {
            Ok(bytes) => {
                let value: serde_json::Value = serde_json::from_slice(&bytes)
                    .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
                let value = resume_proto::normalize_stored(value)
                    .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
                serde_json::from_value(value)
                    .map(Some)
                    .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))
            }
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(err) => Err(err),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(doc: ResumeDoc) -> StoredDoc {
        StoredDoc {
            doc,
            saved_at: "2026-08-11T10:00:00Z".into(),
            template: "column".into(),
            format: "pdf".into(),
            accent: "ink".into(),
            tighten: true,
        }
    }

    fn doc_named(name: &str) -> ResumeDoc {
        let mut doc = ResumeDoc::default();
        doc.contact.name = name.to_string();
        doc
    }

    #[test]
    fn load_returns_none_before_anything_is_saved() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().to_path_buf());
        assert!(store.load().unwrap().is_none());
    }

    #[test]
    fn a_saved_document_comes_back_unchanged() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().to_path_buf());
        store.save(&record(doc_named("Ada"))).unwrap();
        let stored = store.load().unwrap().unwrap();
        assert_eq!(stored.doc.contact.name, "Ada");
        assert_eq!(stored.saved_at, "2026-08-11T10:00:00Z");
    }

    #[test]
    fn saving_twice_keeps_only_the_newer_document() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().to_path_buf());
        store.save(&record(doc_named("Ada"))).unwrap();
        store.save(&record(doc_named("Grace"))).unwrap();
        assert_eq!(store.load().unwrap().unwrap().doc.contact.name, "Grace");
    }

    #[test]
    fn the_chosen_template_comes_back_with_the_document() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().to_path_buf());
        store
            .save(&StoredDoc {
                template: "ledger".into(),
                format: "docx".into(),
                accent: "navy".into(),
                tighten: false,
                ..record(doc_named("Ada"))
            })
            .unwrap();
        let stored = store.load().unwrap().unwrap();
        assert_eq!(stored.template, "ledger");
        assert_eq!(stored.format, "docx");
        assert_eq!(stored.accent, "navy");
        assert!(!stored.tighten);
    }

    /// A file written before the Style screen existed has no `template` key.
    #[test]
    fn a_file_without_a_template_key_still_loads() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().to_path_buf());
        let legacy = r#"{"doc":{"contact":{"name":"Ada","email":"","phone":"","location":"","links":[]},"summary":"","experience":[],"education":[],"projects":[],"skills":[]},"savedAt":"2026-08-11T10:00:00Z"}"#;
        std::fs::write(dir.path().join("resume.json"), legacy).unwrap();
        let stored = store.load().unwrap().expect("legacy file should load");
        assert_eq!(stored.doc.contact.name, "Ada");
        assert_eq!(stored.template, "");
        assert_eq!(stored.format, "");
        assert!(
            !stored.tighten,
            "a file from before the setting must default to off"
        );
    }

    /// The first releases saved skills as a flat list.
    #[test]
    fn a_file_written_before_skills_had_labels_still_loads() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().to_path_buf());
        let legacy = r#"{"doc":{"contact":{"name":"Ada","email":"","phone":"","location":"","links":[]},"summary":"","experience":[],"education":[],"projects":[],"skills":["Rust","Analysis"]},"savedAt":"2026-08-11T10:00:00Z","template":"column"}"#;
        std::fs::write(dir.path().join("resume.json"), legacy).unwrap();

        let stored = store
            .load()
            .unwrap()
            .expect("an older resume must not be discarded");
        assert_eq!(stored.doc.contact.name, "Ada");
        assert_eq!(stored.doc.skills[0].items, vec!["Rust", "Analysis"]);
        assert_eq!(stored.template, "column");
    }

    #[test]
    fn a_corrupt_file_is_reported_and_left_in_place() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().to_path_buf());
        let path = dir.path().join("resume.json");
        std::fs::write(&path, b"{ not json").unwrap();
        let err = store.load().unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
        assert_eq!(std::fs::read(&path).unwrap(), b"{ not json");
    }

    #[test]
    fn a_temp_file_does_not_replace_a_saved_document() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().to_path_buf());
        store.save(&record(doc_named("Ada"))).unwrap();
        std::fs::write(
            dir.path().join("resume.json.tmp"),
            b"{\"doc\":{\"contact\":{\"name\":\"Grace\"}}}",
        )
        .unwrap();
        assert_eq!(store.load().unwrap().unwrap().doc.contact.name, "Ada");
        assert!(dir.path().join("resume.json").is_file());
    }

    #[test]
    fn a_missing_document_is_recovered_from_the_temp_file() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().to_path_buf());
        let stored = record(doc_named("Grace"));
        let json = serde_json::to_vec(&stored).unwrap();
        std::fs::write(dir.path().join("resume.json.tmp"), json).unwrap();
        assert_eq!(store.load().unwrap().unwrap().doc.contact.name, "Grace");
        assert!(dir.path().join("resume.json").is_file());
        assert!(!dir.path().join("resume.json.tmp").exists());
    }

    #[test]
    fn a_document_over_64_kib_saves_and_loads() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().to_path_buf());
        let mut doc = ResumeDoc::default();
        doc.contact.name = "Ada".into();
        doc.summary = "\"".repeat(40_000);
        store.save(&record(doc)).unwrap();
        let loaded = store.load().unwrap().unwrap();
        assert_eq!(loaded.doc.summary.len(), 40_000);
        let encoded = serde_json::to_vec(&loaded).unwrap();
        assert!(encoded.len() > 64 * 1024);
    }
}
