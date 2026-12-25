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

    pub fn spiral_json_bad(&self) -> PathBuf {
        self.dir.join("spiral.json.bad")
    }

    pub fn spiral_json_tmp(&self) -> PathBuf {
        self.dir.join("spiral.json.tmp")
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

    pub fn detect() -> Self {
        Self::at(data_dir().join("app.spiral.resume"))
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

fn data_dir() -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default()
            .join("Library/Application Support")
    }
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        std::env::var_os("HOME")
            .map(|home| PathBuf::from(home).join(".local/share"))
            .unwrap_or_else(std::env::temp_dir)
    }
}

/// Writes a private file (0600) whole or not at all. Each call has its own
/// temporary name, so two writers never share one.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);

    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}.tmp", SEQ.fetch_add(1, Ordering::Relaxed)));
    let tmp = path.with_file_name(name);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let written = options
        .open(&tmp)
        .and_then(|mut file| {
            file.write_all(bytes)?;
            file.sync_all()
        })
        .and_then(|()| replace_file(&tmp, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    written
}

pub fn replace_file(from: &Path, to: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        let wide = |path: &Path| {
            path.as_os_str()
                .encode_wide()
                .chain(std::iter::once(0))
                .collect::<Vec<u16>>()
        };
        let from_w = wide(from);
        let to_w = wide(to);
        const MOVEFILE_REPLACE_EXISTING: u32 = 0x1;
        const MOVEFILE_WRITE_THROUGH: u32 = 0x8;
        extern "system" {
            fn MoveFileExW(existing: *const u16, new: *const u16, flags: u32) -> i32;
        }
        // SAFETY: both pointers are NUL-terminated wide paths that live until the call returns.
        let rc = unsafe {
            MoveFileExW(
                from_w.as_ptr(),
                to_w.as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        };
        if rc == 0 {
            Err(std::io::Error::last_os_error())
        } else {
            Ok(())
        }
    }
    #[cfg(not(windows))]
    {
        std::fs::rename(from, to)
    }
}
