use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Root {
    dir: PathBuf,
}

impl Root {
    pub fn at(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn resolve(app_data: PathBuf) -> Self {
        match std::env::var("SPIRAL_ROOT") {
            Ok(value) if !value.is_empty() => Self::at(value),
            _ => Self::at(app_data),
        }
    }

    pub fn spiral_json(&self) -> PathBuf {
        self.dir.join("spiral.json")
    }

    pub fn settings_json(&self) -> PathBuf {
        self.dir.join("settings.json")
    }

    pub fn thumbs(&self) -> PathBuf {
        self.dir.join("thumbs")
    }

    pub fn wallpapers(&self) -> PathBuf {
        self.dir.join("wallpapers")
    }

    pub fn staging(&self) -> PathBuf {
        self.dir.join("staging")
    }

    pub fn last_page(&self) -> PathBuf {
        self.dir.join("last_page.json")
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn resume_dir(&self) -> PathBuf {
        self.dir.join("resume")
    }

    pub fn lock_file(&self) -> PathBuf {
        self.dir.join("spiral.lock")
    }

    pub fn thumb_ledger(&self) -> PathBuf {
        self.thumbs().join("ledger.json")
    }

    pub fn has_wallpaper_files(&self) -> bool {
        self.settings_json().is_file() || self.thumbs().is_dir() || self.wallpapers().is_dir()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LegacyRoots {
    resume: PathBuf,
}

impl LegacyRoots {
    pub fn at(resume: impl Into<PathBuf>) -> Self {
        Self {
            resume: resume.into(),
        }
    }

    /// Where the old Resume app kept its data, in the OS's app data folder.
    pub fn detect(data_dir: &Path) -> Self {
        Self::at(data_dir.join("app.spiral.resume"))
    }

    pub fn dir(&self) -> &Path {
        &self.resume
    }

    pub fn resume_json(&self) -> PathBuf {
        self.resume.join("resume.json")
    }

    pub fn engine_json(&self) -> PathBuf {
        self.resume.join("engine.json")
    }

    pub fn models(&self) -> PathBuf {
        self.resume.join("models")
    }

    pub fn has_data(&self) -> bool {
        self.resume_json().is_file() || self.engine_json().is_file() || self.models().is_dir()
    }
}

/// Writes a private file (0600) whole or not at all.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;

    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    replace_with(path, |tmp| {
        let mut file = options.open(tmp)?;
        file.write_all(bytes)?;
        file.sync_all()
    })
}

/// Has `make` create a temporary file, then renames it over `path`. Each call
/// has its own temporary name, so two writers never share one.
pub fn replace_with(
    path: &Path,
    make: impl FnOnce(&Path) -> std::io::Result<()>,
) -> std::io::Result<()> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);

    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}.tmp", SEQ.fetch_add(1, Ordering::Relaxed)));
    let tmp = path.with_file_name(name);
    let replaced = make(&tmp).and_then(|()| std::fs::rename(&tmp, path));
    // Also after a rename that worked: between two links to one file it does
    // nothing and leaves both.
    let _ = std::fs::remove_file(&tmp);
    replaced
}
