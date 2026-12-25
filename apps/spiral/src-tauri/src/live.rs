//! Pin still to all Spaces, through Spiral Live (`apps/spiral/live`).
//!
//! `NSWorkspace.setDesktopImageURL` changes the Space in front only (measured
//! on macOS 27.0.1: it writes a per-Space entry in the wallpaper store), so a
//! still reaches other Spaces only when something sets it again there. That
//! something is Spiral Live: a separate, menu-bar-only helper nested at
//! `Contents/Library/LoginItems/Spiral Live.app`, off by default, which makes
//! no network calls and exits as soon as nothing is pinned.
//!
//! The contract is two small files in `<root>/live/`, plus one Darwin
//! notification:
//! - `job.json`, written here: what to pin, and whether to keep it at login.
//! - `status.json`, written by the helper: running, `ackSeq`, login item.
//! - `app.spiral.wallpaper.live.job`, posted here after each job write.
//!
//! The JSON shapes are pinned by fixtures shared with `swift test`
//! (`live/Tests/LiveCoreTests/fixtures`).

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::paths::{self, Root};
use crate::settings::FitMode;
use crate::wallpaper::{self, ActivityEntry, ActivityLog};

pub const BUNDLE_ID: &str = "app.spiral.wallpaper.live";
pub const JOB_CHANGED: &str = "app.spiral.wallpaper.live.job";
const HELPER_APP: &str = "Spiral Live.app";
const MODE_OFF: &str = "off";
const MODE_PIN: &str = "pinStill";
const STILL_EXTENSIONS: [&str; 8] = ["jpg", "jpeg", "png", "heic", "heif", "tif", "tiff", "webp"];
const ACK_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub v: u32,
    pub seq: u64,
    pub mode: String,
    pub still: Option<Still>,
    pub keep_after_restart: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Still {
    pub path: String,
    pub fit: FitMode,
}

impl Job {
    fn off(seq: u64) -> Self {
        Self {
            v: 1,
            seq,
            mode: MODE_OFF.into(),
            still: None,
            keep_after_restart: false,
        }
    }

    /// A pin of `file`. The login choice carries over from the previous job.
    fn pin(previous: Option<&Job>, seq: u64, file: &Path, fit: FitMode) -> Self {
        Self {
            v: 1,
            seq,
            mode: MODE_PIN.into(),
            still: Some(Still {
                path: file.to_string_lossy().to_string(),
                fit,
            }),
            keep_after_restart: previous.is_some_and(|job| job.keep_after_restart),
        }
    }

    pub fn pinned(&self) -> Option<&Still> {
        if self.v != 1 || self.mode != MODE_PIN {
            return None;
        }
        self.still
            .as_ref()
            .filter(|still| still.path.starts_with('/'))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub pid: i32,
    pub running: bool,
    pub ack_seq: u64,
    pub login_item: String,
    pub applied: u64,
    pub error: Option<String>,
}

/// Everything the UI needs to draw the switch honestly.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PinState {
    /// False on Windows, on macOS before 13, or when the helper is missing.
    pub available: bool,
    pub reason: Option<String>,
    pub pinned: bool,
    /// Spiral Live is running now (its menu-bar item is showing).
    pub running: bool,
    pub keep_after_restart: bool,
    /// `off`, `enabled`, `requiresApproval`, `notFound` or `failed`.
    pub login_item: String,
    pub error: Option<String>,
}

pub struct LivePaths {
    dir: PathBuf,
}

impl LivePaths {
    pub fn new(root: &Root) -> Self {
        Self {
            dir: root.dir().join("live"),
        }
    }
    pub fn job(&self) -> PathBuf {
        self.dir.join("job.json")
    }
    pub fn status(&self) -> PathBuf {
        self.dir.join("status.json")
    }
    pub fn pinned_dir(&self) -> PathBuf {
        self.dir.join("pinned")
    }
}

/// The nested helper, or where a development build put it.
pub fn helper_app() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let contents = exe.parent()?.parent()?;
    let nested = contents.join("Library").join("LoginItems").join(HELPER_APP);
    if nested.is_dir() {
        return Some(nested);
    }
    if cfg!(debug_assertions) {
        let dev = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("live")
            .join("build")
            .join(HELPER_APP);
        if dev.is_dir() {
            return Some(dev);
        }
    }
    None
}

pub fn availability() -> Result<PathBuf, &'static str> {
    usable_helper(crate::boot::macos_version_opt(), helper_app())
}

fn usable_helper(
    macos: Option<(u64, u64)>,
    helper: Option<PathBuf>,
) -> Result<PathBuf, &'static str> {
    match macos {
        None => Err("pin_mac_only"),
        Some(version) if version < crate::boot::RESUME_MIN_MACOS => Err("pin_needs_macos13"),
        Some(_) => helper.ok_or("helper_missing"),
    }
}

pub fn read_job(paths: &LivePaths) -> Option<Job> {
    let bytes = std::fs::read(paths.job()).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn write_job(paths: &LivePaths, job: &Job) -> Result<(), String> {
    let bytes = serde_json::to_vec(job).map_err(|_| "pin_failed".to_string())?;
    paths::write_atomic(&paths.job(), &bytes).map_err(|_| "pin_failed".to_string())
}

pub fn read_status(paths: &LivePaths) -> Option<Status> {
    let bytes = std::fs::read(paths.status()).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn next_seq(previous: Option<&Job>) -> u64 {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    now.max(previous.map_or(0, |job| job.seq + 1))
}

pub fn is_still(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| STILL_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// Copies the picture into `live/pinned/<seq>/`, so clearing Spiral's caches
/// can never pull it out from under the helper. Each pin gets a path of its
/// own: the helper compares paths, so a new fit reaches every Space too.
fn keep_copy(paths: &LivePaths, source: &Path, seq: u64) -> Result<PathBuf, String> {
    let name = source
        .file_name()
        .filter(|_| source.is_file() && is_still(source))
        .ok_or_else(|| "pin_not_still".to_string())?;
    let dir = paths.pinned_dir().join(seq.to_string());
    std::fs::create_dir_all(&dir).map_err(|_| "pin_failed".to_string())?;
    let target = dir.join(name);
    if std::fs::copy(source, &target).is_err() {
        let _ = std::fs::remove_dir_all(&dir);
        return Err("pin_failed".into());
    }
    Ok(target)
}

/// Copies `source`, then makes it the pinned still.
fn write_pin(
    root: &Root,
    previous: Option<&Job>,
    source: &Path,
    fit: FitMode,
) -> Result<Job, String> {
    let paths = LivePaths::new(root);
    let seq = next_seq(previous);
    let file = keep_copy(&paths, source, seq)?;
    let job = Job::pin(previous, seq, &file, fit);
    if let Err(err) = write_job(&paths, &job) {
        let _ = std::fs::remove_dir_all(paths.pinned_dir().join(seq.to_string()));
        return Err(err);
    }
    let mut keep = wallpaper::history_files(root);
    keep.extend(
        previous
            .and_then(Job::pinned)
            .map(|still| PathBuf::from(&still.path)),
    );
    recycle(&paths, &file, &keep);
    Ok(job)
}

/// Frees the space of earlier pins without removing their paths. A Space not
/// visited since may still use one, and macOS cannot list what other Spaces
/// show, so each old path becomes a hard link to the new picture. `keep` names
/// the pictures an undo may put back; those stay as they are.
fn recycle(paths: &LivePaths, current: &Path, keep: &[PathBuf]) {
    let keep: Vec<PathBuf> = keep
        .iter()
        .map(PathBuf::as_path)
        .chain([current])
        .filter_map(|path| path.canonicalize().ok())
        .collect();
    let list = |dir: &Path| {
        std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .collect::<Vec<_>>()
    };
    // Earlier versions kept the picture directly in `pinned/`.
    let (dirs, mut files): (Vec<_>, Vec<_>) = list(&paths.pinned_dir())
        .into_iter()
        .partition(|path| path.is_dir());
    files.extend(dirs.iter().flat_map(|dir| list(dir)));
    for old in files {
        if old.canonicalize().is_ok_and(|path| !keep.contains(&path)) {
            let _ = paths::replace_with(&old, |tmp| std::fs::hard_link(current, tmp));
        }
    }
}

#[cfg(target_os = "macos")]
pub fn helper_running() -> bool {
    use objc2_app_kit::NSRunningApplication;
    use objc2_foundation::NSString;
    let apps = NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(
        BUNDLE_ID,
    ));
    apps.iter().any(|app| !app.isTerminated())
}

#[cfg(not(target_os = "macos"))]
pub fn helper_running() -> bool {
    false
}

#[cfg(target_os = "macos")]
fn post_job_changed() {
    extern "C" {
        fn notify_post(name: *const std::ffi::c_char) -> u32;
    }
    let name = std::ffi::CString::new(JOB_CHANGED).expect("static name");
    // SAFETY: a valid NUL-terminated string; notify_post copies it.
    unsafe {
        notify_post(name.as_ptr());
    }
}

#[cfg(not(target_os = "macos"))]
fn post_job_changed() {}

/// Starts Spiral Live through LaunchServices, so it is its own process and
/// outlives this window. `-g` keeps focus where it is.
pub fn launch_args(helper: &Path, root: &Path) -> Vec<std::ffi::OsString> {
    vec![
        "-g".into(),
        "-a".into(),
        helper.as_os_str().to_owned(),
        "--args".into(),
        "--root".into(),
        root.as_os_str().to_owned(),
    ]
}

fn launch(helper: &Path, root: &Root) -> Result<(), String> {
    let status = std::process::Command::new("/usr/bin/open")
        .args(launch_args(helper, root.dir()))
        .status()
        .map_err(|_| "helper_failed".to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err("helper_failed".into())
    }
}

/// The helper has no menu-bar item, so it exited instead of running.
fn menu_bar_failed(status: &Status) -> bool {
    status.error.as_deref() == Some("menu_bar_failed")
}

/// Wait for the helper to say it read job `seq`, in the state we expect, or
/// that it could not start.
fn wait_ack(paths: &LivePaths, seq: u64, running: bool) -> Option<Status> {
    let started = Instant::now();
    loop {
        if let Some(status) = read_status(paths) {
            if status.ack_seq >= seq && (status.running == running || menu_bar_failed(&status)) {
                return Some(status);
            }
        }
        if started.elapsed() > ACK_TIMEOUT {
            return None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

pub fn state(root: &Root) -> PinState {
    let paths = LivePaths::new(root);
    let job = read_job(&paths);
    let status = read_status(&paths);
    let running = helper_running();
    let (available, reason) = match availability() {
        Ok(_) => (true, None),
        Err(reason) => (false, Some(reason.to_string())),
    };
    PinState {
        available,
        reason,
        pinned: job.as_ref().and_then(Job::pinned).is_some(),
        running,
        keep_after_restart: job.as_ref().is_some_and(|job| job.keep_after_restart),
        login_item: status
            .as_ref()
            .map_or_else(|| "off".to_string(), |status| status.login_item.clone()),
        error: status.and_then(|status| status.error),
    }
}

/// Pins `source` (the picture on this Space) and makes sure the helper runs.
pub fn pin(root: &Root, source: &Path, fit: FitMode) -> Result<PinState, String> {
    let helper = availability().map_err(str::to_string)?;
    let paths = LivePaths::new(root);
    let previous = read_job(&paths);
    let job = write_pin(root, previous.as_ref(), source, fit)?;
    start_or_tell(&helper, root)?;
    ActivityLog::at(root.dir()).append(&ActivityEntry::app("apply", "pin"));
    finish(root, &paths, job.seq, true)
}

/// Unpins: the helper reads `mode: off`, removes its login item and exits. The
/// pinned picture stays on disk, because it is still the desktop on each Space.
pub fn unpin(root: &Root) -> Result<PinState, String> {
    let paths = LivePaths::new(root);
    let previous = read_job(&paths);
    let job = Job::off(next_seq(previous.as_ref()));
    write_job(&paths, &job)?;
    let was_running = helper_running();
    post_job_changed();
    ActivityLog::at(root.dir()).append(&ActivityEntry::app("apply", "unpin"));
    if was_running {
        wait_ack(&paths, job.seq, false);
    }
    Ok(state(root))
}

/// "Keep pinned after restart": the helper registers itself with
/// `SMAppService.mainApp` (off by default). Only meaningful while pinned.
pub fn set_keep(root: &Root, keep: bool) -> Result<PinState, String> {
    let helper = availability().map_err(str::to_string)?;
    let paths = LivePaths::new(root);
    let Some(mut job) = read_job(&paths).filter(|job| job.pinned().is_some()) else {
        return Err("pin_off".into());
    };
    job.keep_after_restart = keep;
    job.seq = next_seq(Some(&job));
    write_job(&paths, &job)?;
    start_or_tell(&helper, root)?;
    finish(root, &paths, job.seq, true)
}

/// The pin is on but Spiral Live is not running (Quit in its menu, or a
/// restart without the login item). Opening Wallpaper starts it again.
pub fn resume(root: &Root) -> Result<PinState, String> {
    let helper = availability().map_err(str::to_string)?;
    let paths = LivePaths::new(root);
    let Some(mut job) = read_job(&paths).filter(|job| job.pinned().is_some()) else {
        return Ok(state(root));
    };
    if !helper_running() {
        // A new number, so what the last run wrote is not taken for an answer.
        job.seq = next_seq(Some(&job));
        write_job(&paths, &job)?;
        launch(&helper, root)?;
        ActivityLog::at(root.dir()).append(&ActivityEntry::app("live", "resumed"));
    }
    finish(root, &paths, job.seq, true)
}

/// After Spiral sets a new wallpaper while a pin is on, pin the new one, so
/// the helper does not put the old picture back on the next Space switch.
pub fn follow_apply(root: &Root, applied: &Path, fit: FitMode) {
    let paths = LivePaths::new(root);
    let Some(previous) = read_job(&paths).filter(|job| job.pinned().is_some()) else {
        return;
    };
    if write_pin(root, Some(&previous), applied, fit).is_ok() {
        post_job_changed();
    }
}

fn start_or_tell(helper: &Path, root: &Root) -> Result<(), String> {
    if helper_running() {
        post_job_changed();
        Ok(())
    } else {
        launch(helper, root)
    }
}

fn finish(root: &Root, paths: &LivePaths, seq: u64, running: bool) -> Result<PinState, String> {
    match wait_ack(paths, seq, running) {
        Some(status) if menu_bar_failed(&status) => Err("helper_menu_bar".into()),
        Some(_) => Ok(state(root)),
        None => Err("helper_silent".into()),
    }
}

/// The desktop picture of the main screen on the Space in front.
pub fn current_desktop(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    #[cfg(target_os = "macos")]
    {
        let (tx, rx) = std::sync::mpsc::channel();
        app.run_on_main_thread(move || {
            let _ = tx.send(macos_current());
        })
        .map_err(|_| "pin_failed".to_string())?;
        rx.recv()
            .map_err(|_| "pin_failed".to_string())?
            .ok_or_else(|| "pin_not_still".to_string())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = app;
        Err("pin_mac_only".into())
    }
}

#[cfg(target_os = "macos")]
fn macos_current() -> Option<PathBuf> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSScreen, NSWorkspace};
    let mtm = MainThreadMarker::new()?;
    let screen = NSScreen::mainScreen(mtm)?;
    let url = NSWorkspace::sharedWorkspace().desktopImageURLForScreen(&screen)?;
    url.path().map(|path| PathBuf::from(path.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wallpaper::scratch;

    const FIXTURES: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../live/Tests/LiveCoreTests/fixtures"
    );

    fn fixture(name: &str) -> String {
        std::fs::read_to_string(format!("{FIXTURES}/{name}.json")).expect("fixture")
    }

    #[test]
    fn the_shared_job_fixtures_decode_and_round_trip() {
        let pin: Job = serde_json::from_str(&fixture("job-pin")).unwrap();
        assert_eq!(pin.seq, 1_761_487_200_000);
        assert_eq!(pin.pinned().unwrap().fit, FitMode::Fill);
        assert!(!pin.keep_after_restart);
        let again: Job = serde_json::from_value(serde_json::to_value(&pin).unwrap()).unwrap();
        assert_eq!(again, pin);
        let json = serde_json::to_value(&pin).unwrap();
        assert!(json.get("keepAfterRestart").is_some());

        let off: Job = serde_json::from_str(&fixture("job-off")).unwrap();
        assert!(off.pinned().is_none());
        assert_eq!(
            serde_json::to_value(Job::off(off.seq)).unwrap(),
            serde_json::from_str::<serde_json::Value>(&fixture("job-off")).unwrap()
        );
    }

    #[test]
    fn the_shared_status_fixture_decodes() {
        let status: Status = serde_json::from_str(&fixture("status-running")).unwrap();
        assert!(status.running);
        assert_eq!(status.ack_seq, 1_761_487_200_000);
        assert_eq!(status.login_item, "off");
    }

    #[test]
    fn an_unknown_mode_or_a_relative_path_is_not_a_pin() {
        let mut job = Job::off(1);
        job.mode = "live".into();
        job.still = Some(Still {
            path: "/a.jpg".into(),
            fit: FitMode::Fill,
        });
        assert!(job.pinned().is_none());
        job.mode = MODE_PIN.into();
        assert!(job.pinned().is_some());
        job.still.as_mut().unwrap().path = "a.jpg".into();
        assert!(job.pinned().is_none());
    }

    #[test]
    fn availability_names_why_pin_is_off() {
        let helper = || Some(PathBuf::from("/A/Spiral Live.app"));
        assert_eq!(usable_helper(None, helper()), Err("pin_mac_only"));
        assert_eq!(
            usable_helper(Some((12, 7)), helper()),
            Err("pin_needs_macos13")
        );
        assert_eq!(usable_helper(Some((13, 0)), None), Err("helper_missing"));
        assert_eq!(
            usable_helper(Some((27, 0)), helper()),
            Ok(helper().unwrap())
        );
    }

    #[test]
    fn only_still_pictures_can_be_pinned() {
        assert!(is_still(Path::new("/a/w-1.JPG")));
        assert!(is_still(Path::new("/a/b.heic")));
        assert!(!is_still(Path::new("/a/wallspace.mov")));
        assert!(!is_still(Path::new(
            "/System/Library/Desktop Pictures/Sonoma.madesktop"
        )));
        assert!(!is_still(Path::new("/a/noext")));
    }

    #[test]
    fn the_helper_is_opened_in_the_background_with_the_data_root() {
        let args = launch_args(Path::new("/A/Spiral Live.app"), Path::new("/R"));
        let args: Vec<String> = args
            .iter()
            .map(|a| a.to_string_lossy().to_string())
            .collect();
        assert_eq!(
            args,
            ["-g", "-a", "/A/Spiral Live.app", "--args", "--root", "/R"]
        );
    }

    #[test]
    fn the_sequence_always_moves_forward() {
        let mut job = Job::off(u64::MAX / 2);
        let next = next_seq(Some(&job));
        assert_eq!(next, u64::MAX / 2 + 1);
        job.seq = 1;
        assert!(next_seq(Some(&job)) > 1_700_000_000_000);
    }

    #[test]
    fn a_replaced_pin_keeps_every_old_path_showing_a_picture() {
        let dir = scratch("copy");
        let root = Root::at(&dir);
        let paths = LivePaths::new(&root);
        // Where an earlier version put it.
        let legacy = paths.pinned_dir().join("w-zero.jpg");
        std::fs::create_dir_all(paths.pinned_dir()).unwrap();
        std::fs::write(&legacy, b"zero").unwrap();
        let mut previous = None;
        let mut pinned = Vec::new();
        for name in ["one", "two", "three"] {
            let source = dir.join("w.jpg");
            std::fs::write(&source, name).unwrap();
            let job = write_pin(&root, previous.as_ref(), &source, FitMode::Fill).unwrap();
            pinned.push(PathBuf::from(&job.pinned().unwrap().path));
            previous = Some(job);
        }
        let shows = |path: &Path| std::fs::read_to_string(path).unwrap();
        assert_eq!(shows(&legacy), "three");
        assert_eq!(shows(&pinned[0]), "three");
        assert_eq!(shows(&pinned[1]), "two", "the next undo may need it");
        assert_eq!(shows(&pinned[2]), "three");

        let movie = dir.join("x.mov");
        std::fs::write(&movie, b"m").unwrap();
        assert_eq!(keep_copy(&paths, &movie, 1).unwrap_err(), "pin_not_still");
    }

    #[test]
    fn a_pin_that_undo_points_at_keeps_its_picture() {
        let dir = scratch("undo-pin");
        let root = Root::at(&dir);
        let source = dir.join("w.jpg");
        std::fs::write(&source, "one").unwrap();
        let first = write_pin(&root, None, &source, FitMode::Fill).unwrap();
        let path = first.pinned().unwrap().path.clone();
        let screen = serde_json::json!({ "name": "", "index": 0, "path": path });
        std::fs::write(
            dir.join("history.json"),
            serde_json::json!({ "undo": [[screen]] }).to_string(),
        )
        .unwrap();
        std::fs::write(&source, "two").unwrap();
        let second = write_pin(&root, Some(&first), &source, FitMode::Fill).unwrap();
        write_pin(&root, Some(&second), &source, FitMode::Fill).unwrap();
        assert_eq!(std::fs::read_to_string(path).unwrap(), "one");
    }

    #[test]
    fn a_new_fit_for_the_same_picture_is_a_new_path() {
        let dir = scratch("fit");
        let root = Root::at(&dir);
        let source = dir.join("w.jpg");
        std::fs::write(&source, "one").unwrap();
        let fill = write_pin(&root, None, &source, FitMode::Fill).unwrap();
        let fit = write_pin(&root, Some(&fill), &source, FitMode::Fit).unwrap();
        assert_ne!(fill.pinned().unwrap().path, fit.pinned().unwrap().path);
    }

    #[test]
    fn a_failed_job_write_leaves_the_old_pin_whole() {
        let dir = scratch("job-fails");
        let root = Root::at(&dir);
        let paths = LivePaths::new(&root);
        let source = dir.join("w.jpg");
        std::fs::write(&source, "one").unwrap();
        let first = write_pin(&root, None, &source, FitMode::Fill).unwrap();
        // A folder in the way makes the rename onto job.json fail.
        std::fs::remove_file(paths.job()).unwrap();
        std::fs::create_dir_all(paths.job().join("x")).unwrap();
        std::fs::write(&source, "two").unwrap();
        assert_eq!(
            write_pin(&root, Some(&first), &source, FitMode::Fill).unwrap_err(),
            "pin_failed"
        );
        let old = &first.pinned().unwrap().path;
        assert_eq!(std::fs::read_to_string(old).unwrap(), "one");
        assert_eq!(std::fs::read_dir(paths.pinned_dir()).unwrap().count(), 1);
    }

    #[test]
    fn a_menu_bar_failure_is_an_answer() {
        let dir = scratch("menu-bar");
        let root = Root::at(&dir);
        let paths = LivePaths::new(&root);
        std::fs::create_dir_all(paths.pinned_dir()).unwrap();
        std::fs::write(
            paths.status(),
            r#"{"pid":1,"running":false,"ackSeq":7,"loginItem":"off","applied":0,"error":"menu_bar_failed"}"#,
        )
        .unwrap();
        assert_eq!(
            finish(&root, &paths, 7, true).unwrap_err(),
            "helper_menu_bar"
        );
    }

    #[test]
    fn following_an_apply_moves_the_pin_only_when_pinned() {
        let dir = scratch("follow");
        let root = Root::at(&dir);
        let paths = LivePaths::new(&root);
        let applied = dir.join("w-new.jpg");
        std::fs::write(&applied, b"new").unwrap();
        follow_apply(&root, &applied, FitMode::Fit);
        assert!(read_job(&paths).is_none(), "no pin, no job");

        let mut job = Job::pin(None, 5, Path::new("/old.jpg"), FitMode::Fill);
        job.keep_after_restart = true;
        write_job(&paths, &job).unwrap();
        follow_apply(&root, &applied, FitMode::Fit);
        let moved = read_job(&paths).unwrap();
        assert!(moved.seq > 5);
        assert!(moved.keep_after_restart);
        let still = moved.pinned().unwrap();
        assert_eq!(still.fit, FitMode::Fit);
        assert!(still.path.ends_with("/w-new.jpg"));
        assert!(Path::new(&still.path).starts_with(paths.pinned_dir()));
    }

    #[test]
    fn state_reads_the_job_and_status_files() {
        let dir = scratch("state");
        let root = Root::at(&dir);
        let paths = LivePaths::new(&root);
        let blank = state(&root);
        assert!(!blank.pinned);
        assert!(!blank.keep_after_restart);
        assert_eq!(blank.login_item, "off");

        let mut job: Job = serde_json::from_str(&fixture("job-pin")).unwrap();
        job.keep_after_restart = true;
        write_job(&paths, &job).unwrap();
        std::fs::write(paths.status(), fixture("status-running")).unwrap();
        let pinned = state(&root);
        assert!(pinned.pinned);
        assert!(pinned.keep_after_restart);
        let json = serde_json::to_value(&pinned).unwrap();
        for key in [
            "available",
            "reason",
            "pinned",
            "running",
            "keepAfterRestart",
            "loginItem",
            "error",
        ] {
            assert!(json.get(key).is_some(), "{key}");
        }
    }

    #[test]
    fn unpinning_without_a_running_helper_writes_off_and_keeps_the_picture() {
        let dir = scratch("unpin");
        let root = Root::at(&dir);
        let paths = LivePaths::new(&root);
        let source = dir.join("w-a.jpg");
        std::fs::write(&source, b"a").unwrap();
        let job = write_pin(&root, None, &source, FitMode::Fill).unwrap();
        let desktop = PathBuf::from(&job.pinned().unwrap().path);
        if helper_running() {
            // A real Spiral Live on this Mac would get the notification; skip.
            return;
        }
        let state = unpin(&root).unwrap();
        assert!(!state.pinned);
        assert!(read_job(&paths).unwrap().pinned().is_none());
        assert_eq!(std::fs::read(&desktop).unwrap(), b"a");
        let off = read_job(&paths);
        assert!(write_pin(&root, off.as_ref(), &desktop, FitMode::Fill).is_ok());
        let log = std::fs::read_to_string(root.dir().join("activity.jsonl")).unwrap();
        assert!(log.contains("\"action\":\"unpin\""));
    }
}
