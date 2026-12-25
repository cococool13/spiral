//! The offline model's process.
//!
//! `llama-server` speaks an OpenAI-compatible API on `127.0.0.1`, and every
//! answer goes through the same fact gate as a paid model's.
//!
//! **The binary is not in this repository.** `scripts/build-sidecar.mjs` builds
//! it from a pinned llama.cpp into `binaries/` before packaging. Until it is
//! built, the app reports the offline model as unavailable.

use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

static SPAWNS: AtomicU32 = AtomicU32::new(0);

pub fn spawn_count() -> u32 {
    SPAWNS.load(Ordering::SeqCst)
}

pub struct Running {
    pub url: String,
    pub api_key: String,
    pub pid: u32,
}

#[derive(Default)]
pub struct ModelHost(Option<Sidecar>);

impl ModelHost {
    pub fn run(&mut self, binary: &Path, model: &Path) -> Result<Running, String> {
        SPAWNS.fetch_add(1, Ordering::SeqCst);
        // An earlier model leaves memory before the next one loads.
        self.stop();
        let sidecar = Sidecar::start(binary, model, free_port()?)?;
        let running = Running {
            url: sidecar.url(),
            api_key: sidecar.api_key.clone(),
            pid: sidecar.child.id(),
        };
        self.0 = Some(sidecar);
        Ok(running)
    }

    pub fn stop(&mut self) {
        self.0 = None;
    }

    pub async fn wait_ready(&mut self) -> Result<(), String> {
        match &mut self.0 {
            Some(sidecar) => sidecar.wait_until_ready(READY_ATTEMPTS).await,
            None => Err("The offline engine is not running.".to_string()),
        }
    }
}

pub fn base_url(port: u16) -> String {
    format!("http://127.0.0.1:{port}/v1")
}

/// Ask the OS for a free port rather than guessing one. A hard-coded port
/// collides with whatever else the user is running.
pub fn free_port() -> Result<u16, String> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| format!("Could not find a free port on this machine: {e}."))?;
    listener
        .local_addr()
        .map(|address| address.port())
        .map_err(|e| format!("Could not find a free port on this machine: {e}."))
}

/// The arguments the sidecar is started with. Extracted so the flags can be
/// asserted without launching a process.
pub fn arguments(model: &Path, port: u16, api_key: &str) -> Vec<String> {
    vec![
        "--model".into(),
        model.display().to_string(),
        "--port".into(),
        port.to_string(),
        "--api-key".into(),
        api_key.to_string(),
        // Loopback only. Never 0.0.0.0 — a resume-rewriting server reachable
        // from the local network is not something anyone asked for.
        "--host".into(),
        "127.0.0.1".into(),
        // Room for a batch of bullets and its reply, with headroom for unusually
        // long ones. Bullets are batched in `rewrite`, so this does not have to
        // hold a whole resume — it holds one request.
        "--ctx-size".into(),
        "8192".into(),
        "--n-predict".into(),
        "2048".into(),
        // Thinking off. Qwen3.5 reasons by default, and on this task it spent
        // 3,832 tokens — the entire context — deliberating before it had
        // written a single bullet, so the reply came back empty and every
        // rewrite was discarded. Off, the same request answers in 69 tokens and
        // under two seconds. Nothing is lost: quality here is enforced by the
        // fact gate, not by the model's deliberation.
        "--reasoning".into(),
        "off".into(),
    ]
}

/// A running sidecar. Killed on drop, so closing the window leaves nothing
/// behind — the collection's "close the window and the app is gone" promise
/// covers child processes too.
pub struct Sidecar {
    child: Child,
    port: u16,
    api_key: String,
    /// Closing it ends the child, even when this app dies first.
    #[cfg(windows)]
    _job: KillJob,
}

/// Where Tauri puts an `externalBin` sidecar: **beside the app's own
/// executable**, not under `Resources`. On macOS that is
/// `Spiral Resume.app/Contents/MacOS/llama-server`; in `tauri dev` it is
/// `target/debug/llama-server`. On Windows the bundled sidecar is `llama-server.exe`, because Tauri keeps
/// the extension the file was built with.
pub fn beside_this_binary(name: &str) -> Result<PathBuf, String> {
    let exe = std::env::current_exe()
        .map_err(|e| format!("Could not find this application's own location: {e}."))?;
    let folder = exe
        .parent()
        .ok_or_else(|| "This application is not in a folder.".to_string())?;
    Ok(folder.join(format!("{name}{}", std::env::consts::EXE_SUFFIX)))
}

impl Sidecar {
    pub fn start(binary: &Path, model: &Path, port: u16) -> Result<Self, String> {
        if !binary.exists() {
            return Err(
                "This build has no offline engine bundled. Use your own API key, or the free rule-based pass."
                    .to_string(),
            );
        }
        if !model.exists() {
            return Err(
                "The offline model is not downloaded yet. Download it in Settings first."
                    .to_string(),
            );
        }
        let api_key = random_key()?;
        let mut command = Command::new(binary);
        command
            .args(arguments(model, port, &api_key))
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let child = command
            .spawn()
            .map_err(|e| format!("Could not start the offline engine: {e}."))?;
        #[cfg(windows)]
        let _job = match KillJob::contain(&child) {
            Ok(job) => job,
            Err(err) => {
                let mut child = child;
                let _ = child.kill();
                let _ = child.wait();
                return Err(err);
            }
        };
        Ok(Self {
            child,
            port,
            api_key,
            #[cfg(windows)]
            _job,
        })
    }

    fn exited(&mut self) -> Result<bool, String> {
        self.child
            .try_wait()
            .map(|status| status.is_some())
            .map_err(|err| format!("Could not check the offline engine: {err}."))
    }

    pub async fn wait_until_ready(&mut self, attempts: u32) -> Result<(), String> {
        let client = reqwest::Client::new();
        let health = format!("http://127.0.0.1:{}/health", self.port);
        for _ in 0..attempts {
            if self.exited()? {
                return Err("The offline engine stopped before it was ready.".to_string());
            }
            if let Ok(response) = client.get(&health).bearer_auth(&self.api_key).send().await {
                if response.status().is_success() {
                    return Ok(());
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        }
        Err(
            "The offline model is taking longer than three minutes to load, so the build was stopped. It is usually faster the second time. Build again, or use your own API key."
                .to_string(),
        )
    }

    pub fn url(&self) -> String {
        base_url(self.port)
    }
}

impl Drop for Sidecar {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn random_key() -> Result<String, String> {
    let mut bytes = [0u8; 32];
    fill_random(&mut bytes)?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

#[cfg(unix)]
fn fill_random(buf: &mut [u8]) -> Result<(), String> {
    use std::io::Read;
    let mut file = std::fs::File::open("/dev/urandom")
        .map_err(|err| format!("Spiral could not start the offline engine. {err}"))?;
    file.read_exact(buf)
        .map_err(|err| format!("Spiral could not start the offline engine. {err}"))
}

/// Half-second polls. A 2.5 GB model that is not in the page cache — the first
/// build after a reboot — routinely takes longer than a minute to load. Three
/// minutes covers a cold start on a slow disk and is still finite.
pub const READY_ATTEMPTS: u32 = 360;

/// Checked at compile time, because a runtime test of a constant asserts
/// nothing. Lowering the budget below three minutes stops the build rather than
/// silently reintroducing a timeout that a cold start cannot meet.
const _: () = assert!(READY_ATTEMPTS / 2 >= 180);

#[cfg(windows)]
fn fill_random(buf: &mut [u8]) -> Result<(), String> {
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn SystemFunction036(buffer: *mut u8, length: u32) -> u8;
    }
    let ok = unsafe { SystemFunction036(buf.as_mut_ptr(), buf.len() as u32) };
    if ok == 0 {
        Err("Spiral could not start the offline engine.".to_string())
    } else {
        Ok(())
    }
}

#[cfg(windows)]
struct KillJob(windows_sys::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl KillJob {
    fn contain(child: &Child) -> Result<Self, String> {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
            SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        };
        let failed = || "Spiral could not keep the offline engine with this app.".to_string();
        let handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if handle.is_null() {
            return Err(failed());
        }
        let job = Self(handle);
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let set = unsafe {
            SetInformationJobObject(
                job.0,
                JobObjectExtendedLimitInformation,
                &info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION as *const _,
                std::mem::size_of_val(&info) as u32,
            )
        };
        if set == 0 {
            return Err(failed());
        }
        let assigned = unsafe { AssignProcessToJobObject(job.0, child.as_raw_handle()) };
        if assigned == 0 {
            return Err(failed());
        }
        Ok(job)
    }
}

#[cfg(windows)]
impl Drop for KillJob {
    fn drop(&mut self) {
        unsafe { windows_sys::Win32::Foundation::CloseHandle(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The offline tier's entire promise: nothing leaves this computer.
    #[test]
    fn the_sidecar_is_only_ever_reachable_on_loopback() {
        assert_eq!(base_url(8080), "http://127.0.0.1:8080/v1");
        let args = arguments(Path::new("/models/x.gguf"), 8080, "secret");
        let host = args
            .iter()
            .position(|a| a == "--host")
            .expect("no --host flag");
        assert_eq!(args[host + 1], "127.0.0.1");
        assert!(
            !args.iter().any(|a| a == "0.0.0.0"),
            "the offline engine must never bind a public interface"
        );
        assert!(args
            .windows(2)
            .any(|pair| pair[0] == "--api-key" && pair[1] == "secret"));
    }

    #[test]
    fn the_model_path_and_port_are_passed_through() {
        let args = arguments(Path::new("/models/qwen.gguf"), 51234, "secret");
        assert!(args
            .windows(2)
            .any(|w| w[0] == "--model" && w[1] == "/models/qwen.gguf"));
        assert!(args.windows(2).any(|w| w[0] == "--port" && w[1] == "51234"));
    }

    #[test]
    fn a_free_port_is_asked_for_rather_than_assumed() {
        let first = free_port().unwrap();
        assert!(first > 1024, "got a privileged port: {first}");
    }

    /// Left on, the model thinks until the context is gone and returns nothing.
    /// This flag is the difference between the offline tier working and the
    /// offline tier silently falling back to the free pass on every build.
    #[test]
    fn thinking_is_turned_off() {
        let args = arguments(Path::new("/models/x.gguf"), 8080, "secret");
        let at = args
            .iter()
            .position(|a| a == "--reasoning")
            .expect("no --reasoning flag");
        assert_eq!(args[at + 1], "off");
    }

    #[test]
    fn the_sidecar_is_looked_for_beside_this_binary() {
        let found = beside_this_binary("llama-server").unwrap();
        let exe = std::env::current_exe().unwrap();
        assert_eq!(found.parent(), exe.parent(), "not beside the executable");
        // `llama-server` everywhere, `llama-server.exe` on Windows — the name
        // Tauri actually writes into the bundle on each platform.
        assert_eq!(
            found.file_name().unwrap(),
            std::ffi::OsStr::new(&format!("llama-server{}", std::env::consts::EXE_SUFFIX))
        );
    }

    #[test]
    fn a_missing_binary_or_model_explains_itself() {
        let dir = tempfile::tempdir().unwrap();
        let missing_binary = dir.path().join("llama-server");
        let model = dir.path().join("model.gguf");
        std::fs::write(&model, b"x").unwrap();

        // `Sidecar` deliberately has no `Debug` — it holds a live child
        // process — so the error is read out rather than unwrapped.
        let err = match Sidecar::start(&missing_binary, &model, 8080) {
            Err(err) => err,
            Ok(_) => panic!("a missing binary started something"),
        };
        assert!(err.contains("no offline engine bundled"), "got {err}");

        let binary: PathBuf = std::env::current_exe().unwrap();
        let err = match Sidecar::start(&binary, &dir.path().join("absent.gguf"), 8080) {
            Err(err) => err,
            Ok(_) => panic!("a missing model started something"),
        };
        assert!(err.contains("not downloaded yet"), "got {err}");
    }
}

/// The offline tier, actually running. No other test here starts the engine.
///
/// It is `#[ignore]` because it needs two artifacts that are deliberately not
/// in this repository — a built sidecar and a 2.7 GB model — and because it
/// loads that model, which takes the better part of a minute:
///
/// ```text
/// pnpm build-sidecar
/// SPIRAL_RESUME_MODEL=/path/to/Qwen3.5-4B-Q4_K_M.gguf \
///   cargo test --lib model_host::live -- --ignored --nocapture
/// ```
#[cfg(test)]
mod live {
    use super::*;
    use crate::model::{Bullet, ResumeDoc, Role};

    fn built_sidecar() -> PathBuf {
        let triple = if cfg!(target_arch = "aarch64") {
            "aarch64-apple-darwin"
        } else {
            "x86_64-apple-darwin"
        };
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../binaries")
            .join(format!("llama-server-{triple}"))
    }

    /// A bullet with numbers and proper nouns in it, rewritten by a model that
    /// is running on this machine, and checked by the same fact gate a paid key
    /// answers to. Anything else — a refusal, a hang, an invented number — is
    /// the offline tier not working.
    #[tokio::test]
    #[ignore]
    async fn the_offline_engine_rewrites_a_bullet_and_keeps_every_fact() {
        let model = PathBuf::from(
            std::env::var("SPIRAL_RESUME_MODEL")
                .expect("set SPIRAL_RESUME_MODEL to the downloaded .gguf"),
        );
        let binary = built_sidecar();
        assert!(
            binary.exists(),
            "run `pnpm build-sidecar` first: {binary:?}"
        );

        let mut engine = Sidecar::start(&binary, &model, free_port().unwrap())
            .expect("the engine did not start");
        engine
            .wait_until_ready(READY_ATTEMPTS)
            .await
            .expect("the engine never became ready");

        let doc = ResumeDoc {
            experience: vec![Role {
                id: "exp-0".into(),
                title: "Analyst".into(),
                organization: "Admiralty".into(),
                bullets: vec![Bullet {
                    id: "exp-0-b-0".into(),
                    text: "Was responsible for cutting report turnaround from 9 days to 2 days across 6 teams at the Admiralty".into(),
                }],
                ..Role::default()
            }],
            ..ResumeDoc::default()
        };

        let provider = crate::provider::Provider::Local {
            base_url: engine.url(),
        };
        let (out, outcome) =
            crate::rewrite::rewrite_doc(&doc, &provider, &engine.api_key, "local", "")
                .await
                .expect("the offline rewrite failed");

        let after = &out.experience[0].bullets[0].text;
        println!("before: {}", doc.experience[0].bullets[0].text);
        println!(" after: {after}");
        println!(
            "rewritten {} · rejected {}",
            outcome.rewritten, outcome.rejected
        );

        assert!(!after.is_empty(), "the bullet came back empty");
        // Whether this particular answer was kept or refused, the facts on the
        // page are the ones the user wrote. That is the promise, and it is what
        // running a real model is here to prove.
        for fact in ["9", "2", "6", "Admiralty"] {
            assert!(after.contains(fact), "{fact:?} left the page: {after}");
        }
        assert_eq!(outcome.rewritten + outcome.rejected, 1);
    }
}
