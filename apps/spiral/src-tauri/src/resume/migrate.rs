#[cfg(test)]
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind};
#[cfg(test)]
use std::path::Component;
use std::path::{Path, PathBuf};

use resume_proto::{same_file, ModelRef, ModelRefs};
use serde::Deserialize;

use crate::paths::{LegacyRoots, Root};

const CATALOGUE: &str = include_str!("../../assets/model-catalogue.json");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileOutcome {
    Absent,
    Moved,
    Identical,
    Conflict,
    RecoveredTemp,
    LeftTemp,
    Busy,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModelOutcome {
    Absent,
    Moved,
    Referenced { count: usize },
    Already,
    Busy,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub resume: FileOutcome,
    pub engine: FileOutcome,
    pub models: ModelOutcome,
}

/// Moves the old Resume app's data in. A root chosen with `SPIRAL_ROOT` is a
/// test or a second copy, so the real data stays where it is.
pub fn adopt_app(root: &Root, real: &LegacyRoots) -> io::Result<()> {
    let overridden = std::env::var_os("SPIRAL_ROOT").is_some_and(|dir| !dir.is_empty());
    adopt_unless(overridden, root, real)
}

fn adopt_unless(overridden: bool, root: &Root, real: &LegacyRoots) -> io::Result<()> {
    if overridden {
        return Ok(());
    }
    let _lock = lock(&root.lock_file())?;
    adopt(&mut OsFs, &root.resume_dir(), real.dir()).map(|_| ())
}

/// Held until the returned file is dropped.
fn lock(path: &Path) -> io::Result<File> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path)?;
    file.lock()?;
    Ok(file)
}

pub fn adopt(fs: &mut impl Fs, dest: &Path, legacy: &Path) -> io::Result<Report> {
    fs.create_dir_all(dest)?;
    let resume = adopt_doc(fs, &legacy.join("resume.json"), &dest.join("resume.json"))?;
    let engine = adopt_doc(fs, &legacy.join("engine.json"), &dest.join("engine.json"))?;
    let resume = match resume {
        FileOutcome::Absent => adopt_temp(
            fs,
            &legacy.join("resume.json.tmp"),
            &dest.join("resume.json"),
        )?,
        other => other,
    };
    let models = adopt_models(fs, &legacy.join("models"), dest)?;
    Ok(Report {
        resume,
        engine,
        models,
    })
}

fn adopt_doc(fs: &mut impl Fs, from: &Path, to: &Path) -> io::Result<FileOutcome> {
    if same_file(from, to) {
        return Ok(FileOutcome::Absent);
    }
    let source = fs.is_file(from);
    let dest = fs.is_file(to);
    match (dest, source) {
        (_, false) => Ok(FileOutcome::Absent),
        (false, true) => match relocate_file(fs, from, to) {
            Ok(()) => Ok(FileOutcome::Moved),
            Err(err) if sharing_violation(&err) => Ok(FileOutcome::Busy),
            Err(err) => Err(err),
        },
        (true, true) => {
            let left = match fs.read(to) {
                Ok(bytes) => bytes,
                Err(err) if sharing_violation(&err) => return Ok(FileOutcome::Busy),
                Err(err) => return Err(err),
            };
            let right = match fs.read(from) {
                Ok(bytes) => bytes,
                Err(err) if sharing_violation(&err) => return Ok(FileOutcome::Busy),
                Err(err) => return Err(err),
            };
            if left == right {
                match fs.remove_file(from) {
                    Ok(()) => Ok(FileOutcome::Identical),
                    Err(err) if sharing_violation(&err) => Ok(FileOutcome::Busy),
                    Err(err) => Err(err),
                }
            } else {
                Ok(FileOutcome::Conflict)
            }
        }
    }
}

fn adopt_temp(fs: &mut impl Fs, tmp: &Path, dest: &Path) -> io::Result<FileOutcome> {
    if fs.is_file(dest) || !fs.is_file(tmp) {
        return Ok(FileOutcome::Absent);
    }
    let bytes = fs.read(tmp)?;
    if serde_json::from_slice::<serde_json::Map<String, serde_json::Value>>(&bytes).is_err() {
        return Ok(FileOutcome::LeftTemp);
    }
    match relocate_file(fs, tmp, dest) {
        Ok(()) => Ok(FileOutcome::RecoveredTemp),
        Err(err) if sharing_violation(&err) => Ok(FileOutcome::Busy),
        Err(err) => Err(err),
    }
}

fn relocate_file(fs: &mut impl Fs, from: &Path, to: &Path) -> io::Result<()> {
    match fs.rename(from, to) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == ErrorKind::CrossesDevices => {
            let bytes = fs.read(from)?;
            let name = to
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("file");
            let tmp = to.with_file_name(format!(".{name}.moving"));
            fs.write(&tmp, &bytes)?;
            fs.sync_file(&tmp)?;
            fs.rename(&tmp, to)?;
            fs.remove_file(from)?;
            Ok(())
        }
        Err(err) => Err(err),
    }
}

fn adopt_models(fs: &mut impl Fs, legacy: &Path, dest: &Path) -> io::Result<ModelOutcome> {
    let dest_models = dest.join("models");
    let refs = dest.join("models.ref.json");
    if !fs.is_dir(legacy) {
        return Ok(ModelOutcome::Absent);
    }
    if fs.is_dir(&dest_models) {
        return merge_models(fs, legacy, &dest_models, &refs);
    }
    if let Some(models) = read_refs(fs, &refs) {
        return Ok(ModelOutcome::Referenced {
            count: models.len(),
        });
    }
    match fs.rename(legacy, &dest_models) {
        Ok(()) => Ok(ModelOutcome::Moved),
        Err(err) if err.kind() == ErrorKind::CrossesDevices => {
            let files = fs.files_in(legacy)?;
            let models = model_refs(&files);
            write_refs(fs, &refs, &models)?;
            Ok(ModelOutcome::Referenced { count: files.len() })
        }
        Err(err) if sharing_violation(&err) => Ok(ModelOutcome::Busy),
        Err(err) => Err(err),
    }
}

fn merge_models(
    fs: &mut impl Fs,
    legacy: &Path,
    dest_models: &Path,
    refs: &Path,
) -> io::Result<ModelOutcome> {
    let mut moved = 0usize;
    let mut referenced = Vec::new();
    let mut busy = false;
    for path in fs.files_in(legacy)? {
        let Some(name) = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
        else {
            continue;
        };
        let target = dest_models.join(&name);
        if same_file(&path, &target) {
            continue;
        }
        if fs.is_file(&target) {
            let installed = fs.file_len(&target)?;
            let whole = catalogued(&name).is_some_and(|model| model.bytes == installed);
            if whole || fs.file_len(&path)? == installed {
                // Left behind, it would come back once the installed copy is removed.
                match fs.remove_file(&path) {
                    Ok(()) => {}
                    Err(err) if sharing_violation(&err) => busy = true,
                    Err(err) => return Err(err),
                }
                continue;
            }
        }
        // Replaces a target of another size only once the move succeeds.
        match fs.rename(&path, &target) {
            Ok(()) => moved += 1,
            Err(err) if err.kind() == ErrorKind::CrossesDevices => referenced.push(path),
            Err(err) if sharing_violation(&err) => busy = true,
            Err(err) => return Err(err),
        }
    }
    if !referenced.is_empty() {
        store_refs(fs, refs, model_refs(&referenced))?;
    }
    if busy && moved == 0 && referenced.is_empty() {
        return Ok(ModelOutcome::Busy);
    }
    if !referenced.is_empty() && moved == 0 {
        return Ok(ModelOutcome::Referenced {
            count: referenced.len(),
        });
    }
    if moved == 0 {
        Ok(ModelOutcome::Already)
    } else {
        Ok(ModelOutcome::Moved)
    }
}

fn model_refs(files: &[PathBuf]) -> Vec<ModelRef> {
    files
        .iter()
        .filter_map(|path| {
            let name = path.file_name()?.to_string_lossy();
            Some(ModelRef {
                id: catalogued(&name).map_or_else(|| name.to_string(), |model| model.id),
                path: path.display().to_string(),
            })
        })
        .collect()
}

fn read_refs(fs: &impl Fs, path: &Path) -> Option<Vec<ModelRef>> {
    let bytes = fs.read(path).ok()?;
    let refs: ModelRefs = serde_json::from_slice(&bytes).ok()?;
    Some(refs.models)
}

fn store_refs(fs: &mut impl Fs, path: &Path, extra: Vec<ModelRef>) -> io::Result<()> {
    let mut models = read_refs(fs, path).unwrap_or_default();
    for model in extra {
        if let Some(found) = models.iter_mut().find(|item| item.id == model.id) {
            found.path = model.path;
        } else {
            models.push(model);
        }
    }
    write_refs(fs, path, &models)
}

fn write_refs(fs: &mut impl Fs, path: &Path, models: &[ModelRef]) -> io::Result<()> {
    let body = serde_json::to_vec_pretty(&ModelRefs {
        models: models.to_vec(),
    })
    .map_err(|err| io::Error::new(ErrorKind::InvalidData, err))?;
    let tmp = path.with_extension("json.tmp");
    fs.write(&tmp, &body)?;
    fs.sync_file(&tmp)?;
    fs.rename(&tmp, path)?;
    Ok(())
}

#[derive(Deserialize)]
struct Catalogued {
    id: String,
    file: String,
    bytes: u64,
}

/// The catalogue's entry for a model file, by file name.
fn catalogued(file_name: &str) -> Option<Catalogued> {
    #[derive(Deserialize)]
    struct Catalogue {
        models: Vec<Catalogued>,
    }
    serde_json::from_str::<Catalogue>(CATALOGUE)
        .ok()?
        .models
        .into_iter()
        .find(|model| model.file == file_name)
}

pub trait Fs {
    fn is_file(&self, path: &Path) -> bool;
    fn is_dir(&self, path: &Path) -> bool;
    fn read(&self, path: &Path) -> io::Result<Vec<u8>>;
    fn write(&mut self, path: &Path, bytes: &[u8]) -> io::Result<()>;
    fn remove_file(&mut self, path: &Path) -> io::Result<()>;
    fn create_dir_all(&mut self, path: &Path) -> io::Result<()>;
    fn rename(&mut self, from: &Path, to: &Path) -> io::Result<()>;
    fn files_in(&self, dir: &Path) -> io::Result<Vec<PathBuf>>;
    fn file_len(&self, path: &Path) -> io::Result<u64>;
    fn sync_file(&mut self, path: &Path) -> io::Result<()>;
}

pub struct OsFs;

impl Fs for OsFs {
    fn is_file(&self, path: &Path) -> bool {
        path.is_file()
    }

    fn is_dir(&self, path: &Path) -> bool {
        path.is_dir()
    }

    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        fs::read(path)
    }

    fn write(&mut self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        fs::write(path, bytes)
    }

    fn remove_file(&mut self, path: &Path) -> io::Result<()> {
        fs::remove_file(path)
    }

    fn create_dir_all(&mut self, path: &Path) -> io::Result<()> {
        fs::create_dir_all(path)
    }

    fn rename(&mut self, from: &Path, to: &Path) -> io::Result<()> {
        fs::rename(from, to)
    }

    fn files_in(&self, dir: &Path) -> io::Result<Vec<PathBuf>> {
        let mut files = Vec::new();
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            if entry.file_type()?.is_file() {
                files.push(entry.path());
            }
        }
        files.sort();
        Ok(files)
    }

    fn file_len(&self, path: &Path) -> io::Result<u64> {
        Ok(fs::metadata(path)?.len())
    }

    fn sync_file(&mut self, path: &Path) -> io::Result<()> {
        // Windows flushes only a file opened for writing.
        OpenOptions::new().write(true).open(path)?.sync_all()
    }
}

fn sharing_violation(err: &io::Error) -> bool {
    err.raw_os_error() == Some(32)
}

#[cfg(test)]
#[derive(Clone, Debug)]
enum Node {
    File(Vec<u8>),
    Dir,
}

#[cfg(test)]
pub struct MemFs {
    nodes: BTreeMap<String, Node>,
    cross_dir: bool,
    busy: bool,
    fail_rename_at: Option<u32>,
    renames: u32,
}

#[cfg(test)]
impl MemFs {
    pub fn new() -> Self {
        Self {
            nodes: BTreeMap::new(),
            cross_dir: false,
            busy: false,
            fail_rename_at: None,
            renames: 0,
        }
    }

    pub fn cross_devices(mut self) -> Self {
        self.cross_dir = true;
        self
    }

    pub fn sharing_violation(mut self) -> Self {
        self.busy = true;
        self
    }

    pub fn fail_rename_at(mut self, n: u32) -> Self {
        self.fail_rename_at = Some(n);
        self
    }

    pub fn file(&mut self, path: &Path, bytes: &[u8]) {
        self.write(path, bytes).expect("file");
    }

    pub fn dir(&mut self, path: &Path) {
        self.create_dir_all(path).expect("dir");
    }
}

#[cfg(test)]
impl Fs for MemFs {
    fn is_file(&self, path: &Path) -> bool {
        matches!(self.nodes.get(&key(path)), Some(Node::File(_)))
    }

    fn is_dir(&self, path: &Path) -> bool {
        matches!(self.nodes.get(&key(path)), Some(Node::Dir))
    }

    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        match self.nodes.get(&key(path)) {
            Some(Node::File(bytes)) => Ok(bytes.clone()),
            _ => Err(io::Error::new(ErrorKind::NotFound, "missing file")),
        }
    }

    fn write(&mut self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            self.create_dir_all(parent)?;
        }
        self.nodes.insert(key(path), Node::File(bytes.to_vec()));
        Ok(())
    }

    fn remove_file(&mut self, path: &Path) -> io::Result<()> {
        match self.nodes.remove(&key(path)) {
            Some(Node::File(_)) => Ok(()),
            _ => Err(io::Error::new(ErrorKind::NotFound, "missing file")),
        }
    }

    fn create_dir_all(&mut self, path: &Path) -> io::Result<()> {
        let mut built = PathBuf::new();
        for component in path.components() {
            built.push(component);
            if matches!(component, Component::RootDir | Component::Prefix(_)) {
                continue;
            }
            let name = key(&built);
            self.nodes.entry(name).or_insert(Node::Dir);
        }
        Ok(())
    }

    fn rename(&mut self, from: &Path, to: &Path) -> io::Result<()> {
        self.renames += 1;
        if self.busy {
            return Err(io::Error::from_raw_os_error(32));
        }
        if self.fail_rename_at == Some(self.renames) {
            return Err(io::Error::new(ErrorKind::Interrupted, "crash"));
        }
        if self.cross_dir && from.parent() != to.parent() {
            return Err(io::Error::new(
                ErrorKind::CrossesDevices,
                "cross-device rename",
            ));
        }
        let prefix = key(from);
        let dest = key(to);
        let moved = self
            .nodes
            .iter()
            .filter(|(name, _)| {
                name.as_str() == prefix || name.starts_with(&(prefix.clone() + "/"))
            })
            .map(|(name, node)| (name.clone(), node.clone()))
            .collect::<Vec<_>>();
        if moved.is_empty() {
            return Err(io::Error::new(ErrorKind::NotFound, "missing directory"));
        }
        for (name, _) in &moved {
            self.nodes.remove(name);
        }
        for (name, node) in moved {
            let rest = name.trim_start_matches(&prefix);
            let next = if rest.is_empty() {
                dest.clone()
            } else {
                format!("{dest}{rest}")
            };
            self.nodes.insert(next, node);
        }
        Ok(())
    }

    fn files_in(&self, dir: &Path) -> io::Result<Vec<PathBuf>> {
        let prefix = key(dir);
        let mut files = Vec::new();
        for (name, node) in &self.nodes {
            if !matches!(node, Node::File(_)) {
                continue;
            }
            let Some(rest) = name.strip_prefix(&prefix) else {
                continue;
            };
            let rest = rest.strip_prefix('/').unwrap_or(rest);
            if rest.is_empty() || rest.contains('/') {
                continue;
            }
            files.push(PathBuf::from(name));
        }
        files.sort();
        Ok(files)
    }

    fn file_len(&self, path: &Path) -> io::Result<u64> {
        match self.nodes.get(&key(path)) {
            Some(Node::File(bytes)) => Ok(bytes.len() as u64),
            _ => Err(io::Error::new(ErrorKind::NotFound, "missing file")),
        }
    }

    fn sync_file(&mut self, _path: &Path) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
fn key(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let absolute = text.starts_with('/');
    let mut parts = Vec::new();
    for part in text.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    let joined = parts.join("/");
    if absolute {
        format!("/{joined}")
    } else {
        joined
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dest() -> PathBuf {
        PathBuf::from("/spiral/resume")
    }

    fn legacy() -> PathBuf {
        PathBuf::from("/legacy")
    }

    #[test]
    fn an_exdev_model_move_writes_refs_and_copies_zero_bytes() {
        let mut fs = MemFs::new().cross_devices();
        fs.dir(&legacy().join("models"));
        fs.file(&legacy().join("models/one.gguf"), b"one-model-bytes");
        fs.file(&legacy().join("models/two.gguf"), b"two-model-bytes");
        let report = adopt(&mut fs, &dest(), &legacy()).unwrap();
        assert_eq!(report.models, ModelOutcome::Referenced { count: 2 });
        assert!(!fs.is_file(&dest().join("models/one.gguf")));
        assert_eq!(
            fs.read(&legacy().join("models/one.gguf")).unwrap(),
            b"one-model-bytes"
        );
        assert_eq!(
            fs.read(&legacy().join("models/two.gguf")).unwrap(),
            b"two-model-bytes"
        );
        let refs: ModelRefs =
            serde_json::from_slice(&fs.read(&dest().join("models.ref.json")).unwrap()).unwrap();
        assert_eq!(refs.models.len(), 2);
        assert!(refs.models.iter().any(|model| model.id == "one.gguf"));
        assert!(refs
            .models
            .iter()
            .any(|model| model.path.ends_with("two.gguf")));
        assert!(!fs.is_file(&dest().join("models.ref.json.tmp")));
        let raw = String::from_utf8(fs.read(&dest().join("models.ref.json")).unwrap()).unwrap();
        assert!(!raw.contains("\"dirs\""));
    }

    #[test]
    fn a_cross_device_document_arrives_through_a_temp_file() {
        let mut fs = MemFs::new().cross_devices();
        fs.file(&legacy().join("resume.json"), br#"{"doc":{}}"#);
        let report = adopt(&mut fs, &dest(), &legacy()).unwrap();
        assert_eq!(report.resume, FileOutcome::Moved);
        assert_eq!(
            fs.read(&dest().join("resume.json")).unwrap(),
            br#"{"doc":{}}"#
        );
        assert!(!fs.is_file(&legacy().join("resume.json")));
        assert!(!fs.is_file(&dest().join(".resume.json.moving")));
    }

    #[test]
    fn an_existing_model_folder_is_merged_by_name_and_size() {
        let mut fs = MemFs::new();
        fs.dir(&dest().join("models"));
        fs.file(&dest().join("models/one.gguf"), b"one");
        fs.file(&legacy().join("models/one.gguf"), b"one");
        fs.file(&legacy().join("models/two.gguf"), b"two");
        let report = adopt(&mut fs, &dest(), &legacy()).unwrap();
        assert_eq!(report.models, ModelOutcome::Moved);
        assert_eq!(fs.read(&dest().join("models/one.gguf")).unwrap(), b"one");
        assert_eq!(fs.read(&dest().join("models/two.gguf")).unwrap(), b"two");
        assert!(
            !fs.is_file(&legacy().join("models/one.gguf")),
            "a second copy would come back after the model is removed"
        );
    }

    #[test]
    fn a_model_that_cannot_be_moved_leaves_the_installed_one() {
        let mut fs = MemFs::new().sharing_violation();
        fs.file(&dest().join("models/one.gguf"), b"short");
        fs.file(&legacy().join("models/one.gguf"), b"the full model");
        let report = adopt(&mut fs, &dest(), &legacy()).unwrap();
        assert_eq!(report.models, ModelOutcome::Busy);
        assert_eq!(fs.read(&dest().join("models/one.gguf")).unwrap(), b"short");
        assert!(fs.is_file(&legacy().join("models/one.gguf")));
    }

    #[test]
    fn a_whole_installed_model_is_not_replaced_by_a_broken_one() {
        let dir = tempfile::tempdir().unwrap();
        let (dest, legacy) = (dir.path().join("resume"), dir.path().join("legacy"));
        let name = "Qwen3.5-2B-Q4_K_M.gguf";
        let whole = catalogued(name).unwrap().bytes;
        for root in [&dest, &legacy] {
            fs::create_dir_all(root.join("models")).unwrap();
        }
        // Sparse, so it takes no space.
        File::create(dest.join("models").join(name))
            .unwrap()
            .set_len(whole)
            .unwrap();
        fs::write(legacy.join("models").join(name), b"truncated").unwrap();
        adopt(&mut OsFs, &dest, &legacy).unwrap();
        let kept = fs::metadata(dest.join("models").join(name)).unwrap();
        assert_eq!(kept.len(), whole);
        assert!(!legacy.join("models").join(name).exists());
    }

    #[cfg(unix)]
    #[test]
    fn an_old_folder_that_links_to_the_new_one_loses_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let (dest, legacy) = (dir.path().join("resume"), dir.path().join("legacy"));
        fs::create_dir_all(dest.join("models")).unwrap();
        fs::write(dest.join("resume.json"), b"{}").unwrap();
        fs::write(dest.join("models/one.gguf"), b"one").unwrap();
        std::os::unix::fs::symlink(&dest, &legacy).unwrap();
        adopt(&mut OsFs, &dest, &legacy).unwrap();
        assert!(dest.join("resume.json").is_file());
        assert!(dest.join("models/one.gguf").is_file());
    }

    #[test]
    fn an_overridden_root_leaves_the_real_resume_folder_alone() {
        let dir = tempfile::tempdir().unwrap();
        let root = Root::at(dir.path().join("spiral"));
        let old = dir.path().join("app.spiral.resume");
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("resume.json"), b"{}").unwrap();
        adopt_unless(true, &root, &LegacyRoots::at(&old)).unwrap();
        assert!(old.join("resume.json").is_file());
        assert!(!root.resume_dir().join("resume.json").exists());

        adopt_unless(false, &root, &LegacyRoots::at(&old)).unwrap();
        assert!(!old.join("resume.json").exists());
        assert!(root.resume_dir().join("resume.json").is_file());
    }

    #[test]
    fn a_shorter_model_with_the_same_name_is_replaced() {
        let mut fs = MemFs::new();
        fs.dir(&dest().join("models"));
        fs.file(&dest().join("models/one.gguf"), b"short");
        fs.file(&legacy().join("models/one.gguf"), b"the full model");
        let report = adopt(&mut fs, &dest(), &legacy()).unwrap();
        assert_eq!(report.models, ModelOutcome::Moved);
        assert_eq!(
            fs.read(&dest().join("models/one.gguf")).unwrap(),
            b"the full model"
        );
        assert!(!fs.is_file(&legacy().join("models/one.gguf")));
    }

    #[test]
    fn new_model_refs_are_merged_into_the_existing_list() {
        let mut fs = MemFs::new().cross_devices();
        fs.dir(&dest().join("models"));
        fs.file(&dest().join("models/keep.gguf"), b"keep");
        fs.file(&legacy().join("models/extra.gguf"), b"extra");
        fs.file(
            &dest().join("models.ref.json"),
            br#"{"models":[{"id":"old","path":"/legacy/old.gguf"}]}"#,
        );
        let report = adopt(&mut fs, &dest(), &legacy()).unwrap();
        assert!(matches!(
            report.models,
            ModelOutcome::Referenced { count: 1 }
        ));
        let refs: ModelRefs =
            serde_json::from_slice(&fs.read(&dest().join("models.ref.json")).unwrap()).unwrap();
        assert!(refs.models.iter().any(|model| model.id == "old"));
        assert!(refs.models.iter().any(|model| model.id == "extra.gguf"));
        assert_eq!(fs.read(&dest().join("models/keep.gguf")).unwrap(), b"keep");
        assert_eq!(
            fs.read(&legacy().join("models/extra.gguf")).unwrap(),
            b"extra"
        );
    }

    #[test]
    fn a_sharing_violation_leaves_the_files_for_the_next_launch() {
        let mut fs = MemFs::new().sharing_violation();
        fs.file(&legacy().join("resume.json"), br#"{"doc":{}}"#);
        fs.dir(&legacy().join("models"));
        fs.file(&legacy().join("models/one.gguf"), b"one");
        let report = adopt(&mut fs, &dest(), &legacy()).unwrap();
        assert_eq!(report.resume, FileOutcome::Busy);
        assert_eq!(report.models, ModelOutcome::Busy);
        assert_eq!(
            fs.read(&legacy().join("resume.json")).unwrap(),
            br#"{"doc":{}}"#
        );
        assert!(!fs.is_file(&dest().join("resume.json")));
        assert_eq!(fs.read(&legacy().join("models/one.gguf")).unwrap(), b"one");
        assert!(!fs.is_dir(&dest().join("models")));
    }

    #[test]
    fn invalid_model_refs_are_not_treated_as_done() {
        let mut fs = MemFs::new();
        fs.file(&dest().join("models.ref.json"), b"not json");
        fs.file(&legacy().join("models/one.gguf"), b"one");
        let report = adopt(&mut fs, &dest(), &legacy()).unwrap();
        assert_eq!(report.models, ModelOutcome::Moved);
        assert_eq!(fs.read(&dest().join("models/one.gguf")).unwrap(), b"one");
    }

    #[test]
    fn a_crash_between_resume_json_and_engine_json_retries_only_the_missing_file() {
        let mut fs = MemFs::new().fail_rename_at(2);
        fs.file(&legacy().join("resume.json"), b"{\"name\":\"Ada\"}");
        fs.file(&legacy().join("engine.json"), b"{\"provider\":\"local\"}");
        let err = adopt(&mut fs, &dest(), &legacy()).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::Interrupted);
        assert!(fs.is_file(&dest().join("resume.json")));
        assert!(fs.is_file(&legacy().join("engine.json")));
        assert!(!fs.is_file(&dest().join("engine.json")));

        fs.fail_rename_at = None;
        let report = adopt(&mut fs, &dest(), &legacy()).unwrap();
        assert_eq!(report.resume, FileOutcome::Absent);
        assert_eq!(report.engine, FileOutcome::Moved);
        assert_eq!(
            fs.read(&dest().join("resume.json")).unwrap(),
            b"{\"name\":\"Ada\"}"
        );
        assert_eq!(
            fs.read(&dest().join("engine.json")).unwrap(),
            b"{\"provider\":\"local\"}"
        );
        assert!(!fs.is_file(&legacy().join("engine.json")));
    }

    #[test]
    fn a_settings_only_legacy_root_moves_engine_json_and_does_not_invent_resume_json() {
        let mut fs = MemFs::new();
        fs.file(
            &legacy().join("engine.json"),
            b"{\"provider\":\"compatible\"}",
        );
        let report = adopt(&mut fs, &dest(), &legacy()).unwrap();
        assert_eq!(report.resume, FileOutcome::Absent);
        assert_eq!(report.engine, FileOutcome::Moved);
        assert!(!fs.is_file(&dest().join("resume.json")));
        assert_eq!(
            fs.read(&dest().join("engine.json")).unwrap(),
            b"{\"provider\":\"compatible\"}"
        );
    }

    #[test]
    fn same_size_different_bytes_are_a_conflict_and_identical_bytes_drop_the_source() {
        let mut conflict = MemFs::new();
        conflict.file(&dest().join("resume.json"), b"aaaa");
        conflict.file(&legacy().join("resume.json"), b"bbbb");
        conflict.file(&dest().join("engine.json"), b"same");
        conflict.file(&legacy().join("engine.json"), b"same");
        let report = adopt(&mut conflict, &dest(), &legacy()).unwrap();
        assert_eq!(report.resume, FileOutcome::Conflict);
        assert_eq!(report.engine, FileOutcome::Identical);
        assert_eq!(conflict.read(&dest().join("resume.json")).unwrap(), b"aaaa");
        assert_eq!(
            conflict.read(&legacy().join("resume.json")).unwrap(),
            b"bbbb"
        );
        assert!(!conflict.is_file(&legacy().join("engine.json")));
    }

    #[test]
    fn a_valid_temp_file_fills_a_missing_resume_and_a_corrupt_one_stays() {
        let mut fs = MemFs::new();
        fs.file(&legacy().join("resume.json.tmp"), b"{\"contact\":{}}");
        let report = adopt(&mut fs, &dest(), &legacy()).unwrap();
        assert_eq!(report.resume, FileOutcome::RecoveredTemp);
        assert!(fs.is_file(&dest().join("resume.json")));

        let mut broken = MemFs::new();
        broken.file(&legacy().join("resume.json.tmp"), b"not json");
        let report = adopt(&mut broken, &dest(), &legacy()).unwrap();
        assert_eq!(report.resume, FileOutcome::LeftTemp);
        assert!(broken.is_file(&legacy().join("resume.json.tmp")));
        assert!(!broken.is_file(&dest().join("resume.json")));
    }

    #[test]
    fn the_migration_lock_is_exclusive() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("new/spiral.lock");
        let held = lock(&path).unwrap();
        let second = File::open(&path).unwrap();
        assert!(second.try_lock().is_err());
        drop(held);
        assert!(second.try_lock().is_ok());
    }
}
