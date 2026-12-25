use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{mpsc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use resume_proto::{
    cache_relative, decode_from, encode_to, Call, Event, FromEngine, ProviderId, ToEngine,
};
use serde_json::Value;

#[cfg(unix)]
use super::pidfile::libc_kill;

pub const STOPPED: &str = "Resume's engine stopped. Try again.";
pub const MISMATCH: &str =
    "Resume's engine does not match this version of Spiral. Reinstall Spiral.";
pub const MISSING: &str = "Resume's engine is not in this build.";

const IDLE: Duration = Duration::from_secs(2);
const HELLO_LIMIT: Duration = Duration::from_secs(5);
const CRASH_WINDOW: Duration = Duration::from_secs(10);
const REQUEST_LIMIT: Duration = Duration::from_secs(6 * 60);
const QUIET_LIMIT: Duration = Duration::from_secs(3 * 60);
const WAIT_SLICE: Duration = Duration::from_millis(200);
const BAD_REPLY: &str = "Resume's engine sent a reply Spiral could not use. Try again.";
const TOO_SLOW: &str = "Resume's engine did not answer in time. Try again.";

fn exchange_expired(keeps_engine: bool, since_start: Duration, since_heard: Duration) -> bool {
    if keeps_engine {
        since_heard > QUIET_LIMIT
    } else {
        since_start > REQUEST_LIMIT
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    Stopped,
    Spawning,
    Idle,
    Busy { inflight: u32 },
    Crashed { at: Instant },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    Spawn,
    Cancel,
    Shutdown,
    Tell(&'static str),
}

pub trait Clock {
    fn now(&self) -> Instant;
}

#[derive(Clone, Copy, Debug)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        Instant::now()
    }
}

#[cfg(test)]
#[derive(Clone, Debug)]
pub struct ManualClock {
    origin: Instant,
    offset: Duration,
}

#[cfg(test)]
impl ManualClock {
    pub fn new() -> Self {
        Self {
            origin: Instant::now(),
            offset: Duration::ZERO,
        }
    }

    pub fn advance(&mut self, by: Duration) {
        self.offset += by;
    }
}

#[cfg(test)]
impl Clock for ManualClock {
    fn now(&self) -> Instant {
        self.origin + self.offset
    }
}

pub struct Machine<C> {
    clock: C,
    phase: Phase,
    idle_at: Option<Instant>,
    crashes: Vec<Instant>,
    drain: bool,
    pending: Option<bool>,
    hard_stop: bool,
}

impl<C: Clock> Machine<C> {
    pub fn new(clock: C) -> Self {
        Self {
            clock,
            phase: Phase::Stopped,
            idle_at: None,
            crashes: Vec::new(),
            drain: false,
            pending: None,
            hard_stop: false,
        }
    }

    #[cfg(test)]
    pub fn phase(&self) -> &Phase {
        &self.phase
    }

    #[cfg(test)]
    pub fn clock_mut(&mut self) -> &mut C {
        &mut self.clock
    }

    /// Forgives old crashes. The first call starts the engine, and one that is still
    /// running, such as a download, is left alone.
    pub fn activate(&mut self) {
        self.hard_stop = false;
        self.crashes.clear();
    }

    pub fn hello(&mut self) {
        self.phase = Phase::Idle;
        self.idle_at = Some(self.clock.now());
        if let Some(keeps) = self.pending.take() {
            self.begin(keeps);
        }
    }

    pub fn call(&mut self, keeps_engine: bool) -> Vec<Effect> {
        if self.hold_hard_stop() {
            return vec![Effect::Tell(STOPPED)];
        }
        match self.phase {
            Phase::Stopped | Phase::Crashed { .. } => {
                self.pending = Some(keeps_engine);
                self.spawn()
            }
            Phase::Idle | Phase::Busy { .. } => {
                self.begin(keeps_engine);
                Vec::new()
            }
            Phase::Spawning => {
                self.pending = Some(keeps_engine);
                Vec::new()
            }
        }
    }

    pub fn reply(&mut self) {
        let Phase::Busy { inflight } = self.phase else {
            return;
        };
        if inflight > 1 {
            self.phase = Phase::Busy {
                inflight: inflight - 1,
            };
        } else {
            self.drain = false;
            self.phase = Phase::Idle;
            self.idle_at = Some(self.clock.now());
        }
    }

    /// A download keeps its engine; `tick` stops it once the download is done.
    pub fn leave(&mut self) -> Vec<Effect> {
        let downloading = match self.phase {
            Phase::Stopped | Phase::Crashed { .. } => return Vec::new(),
            Phase::Busy { .. } => self.drain,
            Phase::Spawning => self.pending == Some(true),
            Phase::Idle => false,
        };
        if downloading {
            return Vec::new();
        }
        self.stop();
        vec![Effect::Cancel, Effect::Shutdown]
    }

    pub fn stop(&mut self) {
        self.phase = Phase::Stopped;
        self.idle_at = None;
        self.drain = false;
        self.pending = None;
    }

    pub fn tick(&mut self) -> Vec<Effect> {
        let idle = self.phase == Phase::Idle
            && self
                .idle_at
                .is_some_and(|since| self.clock.now().saturating_duration_since(since) >= IDLE);
        if !idle {
            return Vec::new();
        }
        self.stop();
        vec![Effect::Shutdown]
    }

    fn spawn(&mut self) -> Vec<Effect> {
        if self.hold_hard_stop() {
            return vec![Effect::Tell(STOPPED)];
        }
        self.phase = Phase::Spawning;
        self.idle_at = None;
        self.drain = false;
        vec![Effect::Spawn]
    }

    fn begin(&mut self, keeps_engine: bool) {
        let inflight = match self.phase {
            Phase::Busy { inflight } => inflight,
            _ => 0,
        };
        self.phase = Phase::Busy {
            inflight: inflight + 1,
        };
        self.idle_at = None;
        if keeps_engine {
            self.drain = true;
        }
    }

    fn hold_hard_stop(&mut self) -> bool {
        if !self.hard_stop {
            return false;
        }
        let cooled = self
            .crashes
            .last()
            .is_none_or(|last| self.clock.now().saturating_duration_since(*last) > CRASH_WINDOW);
        if cooled {
            self.hard_stop = false;
            self.crashes.clear();
            false
        } else {
            true
        }
    }

    pub fn child_exit(&mut self) -> Vec<Effect> {
        let at = self.clock.now();
        self.phase = Phase::Crashed { at };
        self.crashes.push(at);
        self.drain = false;
        self.pending = None;
        if self.crashes.len() >= 2 {
            let previous = self.crashes[self.crashes.len() - 2];
            if at.saturating_duration_since(previous) <= CRASH_WINDOW {
                self.hard_stop = true;
                return vec![Effect::Tell(STOPPED)];
            }
        }
        Vec::new()
    }
}

pub fn accept_hello(line: &str, expected: &str) -> Result<(), String> {
    match decode_from(line.trim_end()).map_err(|err| err.message)? {
        FromEngine::Hello { version } if version == expected => Ok(()),
        _ => Err(MISMATCH.into()),
    }
}

#[derive(Debug)]
struct ExchangeError {
    message: String,
    protocol: bool,
}

impl ExchangeError {
    fn protocol(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            protocol: true,
        }
    }

    fn failed(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            protocol: false,
        }
    }
}

#[derive(Debug)]
enum LineStep {
    Continue,
    Write(ToEngine),
    Done(Value),
}

fn classify_line(
    line: &str,
    request: u64,
    answer_key: &mut dyn FnMut(ProviderId) -> Result<Option<String>, String>,
    on_event: &mut dyn FnMut(Event),
) -> Result<LineStep, ExchangeError> {
    let message = decode_from(line).map_err(|_| ExchangeError::protocol(BAD_REPLY))?;
    match message {
        FromEngine::Event { id, event } => {
            if id != request {
                return Err(ExchangeError::protocol(BAD_REPLY));
            }
            on_event(event);
            Ok(LineStep::Continue)
        }
        FromEngine::Ask { id, question } => {
            if id != request {
                return Err(ExchangeError::protocol(BAD_REPLY));
            }
            let resume_proto::Ask::ProviderKey { provider } = question;
            let key = answer_key(provider).map_err(ExchangeError::protocol)?;
            Ok(LineStep::Write(ToEngine::Answer {
                id,
                answer: resume_proto::Answer::ProviderKey { key },
            }))
        }
        FromEngine::Reply {
            id,
            ok,
            body,
            message,
        } => {
            if id != request {
                return Err(ExchangeError::protocol(BAD_REPLY));
            }
            if !ok {
                return Err(ExchangeError::failed(
                    message.unwrap_or_else(|| STOPPED.into()),
                ));
            }
            let body = body.unwrap_or(Value::Null);
            check_cache_paths(&body).map_err(ExchangeError::protocol)?;
            Ok(LineStep::Done(body))
        }
        FromEngine::Hello { .. } => Err(ExchangeError::protocol(BAD_REPLY)),
    }
}

fn check_cache_paths(body: &Value) -> Result<(), String> {
    if let Some(pages) = body.get("pages").and_then(Value::as_array) {
        for page in pages {
            if let Some(path) = page.as_str() {
                cache_relative(path).map_err(|err| err.message)?;
            }
        }
    }
    if let Some(thumbs) = body.get("thumbs").and_then(Value::as_array) {
        for thumb in thumbs {
            if let Some(path) = thumb.get("file").and_then(Value::as_str) {
                if path.is_empty() {
                    continue;
                }
                cache_relative(path).map_err(|err| err.message)?;
            }
        }
    }
    Ok(())
}

pub struct Link {
    state: Mutex<ProcessState>,
    stdin: Mutex<Option<Box<dyn Write + Send>>>,
    exchange: Mutex<()>,
}

struct ProcessState {
    machine: Machine<SystemClock>,
    child: Option<Child>,
    incoming: Option<mpsc::Receiver<Result<String, String>>>,
    reader: Option<JoinHandle<()>>,
    next_id: u64,
    inflight: Option<u64>,
    resume_dir: Option<PathBuf>,
}

impl Link {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(ProcessState {
                machine: Machine::new(SystemClock),
                child: None,
                incoming: None,
                reader: None,
                next_id: 1,
                inflight: None,
                resume_dir: None,
            }),
            stdin: Mutex::new(None),
            exchange: Mutex::new(()),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, ProcessState> {
        self.state.lock().expect("resume")
    }

    pub fn activate(&self) {
        self.lock().machine.activate();
    }

    pub fn leave(&self) {
        let effects = self.lock().machine.leave();
        self.apply(&effects);
    }

    fn send(&self, message: &ToEngine) -> Result<(), String> {
        let bytes = encode_to(message).map_err(|err| err.message)?;
        let mut stdin = self.stdin.lock().expect("resume stdin");
        let Some(stdin) = stdin.as_mut() else {
            return Err(STOPPED.into());
        };
        stdin
            .write_all(&bytes)
            .and_then(|_| stdin.write_all(b"\n"))
            .and_then(|_| stdin.flush())
            .map_err(|err| err.to_string())
    }

    pub fn poll(&self) {
        let effects = {
            let mut state = self.lock();
            if state.child.is_none() {
                return;
            }
            if take_exit(&mut state) {
                state.machine.child_exit()
            } else {
                state.machine.tick()
            }
        };
        if !effects.is_empty() {
            self.apply(&effects);
        }
    }

    pub fn dispatch(
        &self,
        resume_dir: &Path,
        licensed: bool,
        call: &Call,
        mut answer_key: impl FnMut(ProviderId) -> Result<Option<String>, String>,
        mut on_event: impl FnMut(Event),
    ) -> Result<Value, String> {
        let _exchange = self.exchange.lock().expect("resume exchange");
        let mut state = self.lock();
        if take_exit(&mut state) {
            state.machine.child_exit();
        }
        let refused = state
            .machine
            .call(call.keeps_engine())
            .iter()
            .any(|effect| matches!(effect, Effect::Tell(_)));
        drop(state);
        if refused {
            return Err(STOPPED.into());
        }
        if let Err(err) = self.ensure(resume_dir) {
            self.lock().machine.stop();
            return Err(err);
        }
        let mut state = self.lock();
        let id = state.next_id;
        state.next_id = state.next_id.saturating_add(1);
        state.inflight = Some(id);
        let incoming = state.incoming.take();
        drop(state);
        let Some(incoming) = incoming else {
            self.fail_protocol();
            return Err(MISSING.into());
        };
        if let Err(err) = self.send(&ToEngine::Request {
            id,
            licensed,
            call: call.clone(),
        }) {
            self.fail_protocol();
            return Err(err);
        }
        let started = Instant::now();
        let mut heard = started;
        let body = loop {
            if exchange_expired(call.keeps_engine(), started.elapsed(), heard.elapsed()) {
                self.fail_protocol();
                return Err(TOO_SLOW.into());
            }
            if self.lock().child.is_none() {
                self.finish(None);
                return Err(STOPPED.into());
            }
            match incoming.recv_timeout(WAIT_SLICE) {
                Ok(Ok(line)) => {
                    heard = Instant::now();
                    match classify_line(&line, id, &mut answer_key, &mut on_event) {
                        Ok(LineStep::Done(body)) => break body,
                        Ok(LineStep::Continue) => {}
                        Ok(LineStep::Write(message)) => {
                            if let Err(err) = self.send(&message) {
                                self.fail_protocol();
                                return Err(err);
                            }
                        }
                        Err(err) if err.protocol => {
                            self.fail_protocol();
                            return Err(err.message);
                        }
                        Err(err) => {
                            self.finish(Some(incoming));
                            return Err(err.message);
                        }
                    }
                }
                Ok(Err(_)) => {
                    self.fail_protocol();
                    return Err(BAD_REPLY.into());
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    self.finish(None);
                    return Err(STOPPED.into());
                }
            }
        };
        self.finish(Some(incoming));
        Ok(body)
    }

    fn finish(&self, incoming: Option<mpsc::Receiver<Result<String, String>>>) {
        let mut state = self.lock();
        if let Some(incoming) = incoming {
            state.incoming = Some(incoming);
        }
        state.inflight = None;
        state.machine.reply();
    }

    fn fail_protocol(&self) {
        self.lock().machine.stop();
        self.stop_child();
    }

    fn ensure(&self, resume_dir: &Path) -> Result<(), String> {
        if self.lock().child.is_some() {
            return Ok(());
        }
        let binary = engine_binary().ok_or_else(|| MISSING.to_string())?;
        crate::resume::pidfile::reap_stale(&resume_dir.join("engine.pid"), &binary);
        let llama = binary.with_file_name(format!("llama-server{}", std::env::consts::EXE_SUFFIX));
        crate::resume::pidfile::reap_stale(&resume_dir.join("llama.pid"), &llama);
        std::fs::create_dir_all(resume_dir).map_err(|err| err.to_string())?;
        let mut command = Command::new(&binary);
        command
            .env("SPIRAL_RESUME_DIR", resume_dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = command.spawn().map_err(|err| err.to_string())?;
        let stdout = child.stdout.take().ok_or_else(|| MISSING.to_string())?;
        let stdin = child.stdin.take().ok_or_else(|| MISSING.to_string())?;
        let (tx, rx) = mpsc::channel();
        let reader = std::thread::spawn(move || read_stdout(stdout, tx));
        let hello = match rx.recv_timeout(HELLO_LIMIT) {
            Ok(Ok(line)) => accept_hello(&line, env!("CARGO_PKG_VERSION")),
            _ => {
                self.lock().machine.child_exit();
                Err(TOO_SLOW.into())
            }
        };
        let mut state = self.lock();
        // The person can leave while the engine is starting.
        let hello = hello.and_then(|()| match state.machine.phase {
            Phase::Spawning => Ok(()),
            _ => Err(STOPPED.into()),
        });
        if let Err(err) = hello {
            drop(state);
            let _ = child.kill();
            kill_group(child.id());
            let _ = child.wait();
            let _ = reader.join();
            return Err(err);
        }
        state.machine.hello();
        let _ = std::fs::write(
            resume_dir.join("engine.pid"),
            resume_proto::format_pid(child.id(), &binary),
        );
        state.child = Some(child);
        state.incoming = Some(rx);
        state.reader = Some(reader);
        state.resume_dir = Some(resume_dir.to_path_buf());
        drop(state);
        *self.stdin.lock().expect("resume stdin") = Some(Box::new(stdin));
        Ok(())
    }

    fn apply(&self, effects: &[Effect]) {
        for effect in effects {
            match effect {
                Effect::Shutdown => {
                    let _ = self.send(&ToEngine::Shutdown);
                    self.stop_child();
                }
                Effect::Cancel => {
                    let id = self.lock().inflight;
                    if let Some(id) = id {
                        let _ = self.send(&ToEngine::Cancel { id });
                    }
                }
                Effect::Spawn | Effect::Tell(_) => {}
            }
        }
    }

    fn stop_child(&self) {
        let taken = {
            let mut state = self.lock();
            let child = state.child.take();
            let reader = state.reader.take();
            let dir = state.resume_dir.take();
            state.incoming.take();
            state.inflight = None;
            (child, reader, dir)
        };
        {
            let mut stdin = self.stdin.lock().expect("resume stdin");
            *stdin = None;
        }
        let Some(mut child) = taken.0 else {
            if let Some(reader) = taken.1 {
                let _ = reader.join();
            }
            return;
        };
        let started = Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) if started.elapsed() < Duration::from_millis(500) => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                _ => {
                    let pid = child.id();
                    let _ = child.kill();
                    kill_group(pid);
                    break;
                }
            }
        }
        kill_group(child.id());
        let _ = child.wait();
        if let Some(reader) = taken.1 {
            let _ = reader.join();
        }
        if let Some(dir) = taken.2 {
            let _ = std::fs::remove_file(dir.join("engine.pid"));
            let _ = std::fs::remove_file(dir.join("llama.pid"));
        }
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        if self.state.lock().expect("resume").child.is_some() {
            self.apply(&[Effect::Shutdown]);
        }
    }
}

fn take_exit(state: &mut ProcessState) -> bool {
    let exited = state
        .child
        .as_mut()
        .and_then(|child| child.try_wait().ok())
        .flatten()
        .is_some();
    if !exited {
        return false;
    }
    if let Some(mut child) = state.child.take() {
        kill_group(child.id());
        let _ = child.wait();
    }
    if let Some(dir) = state.resume_dir.take() {
        let _ = std::fs::remove_file(dir.join("engine.pid"));
        let _ = std::fs::remove_file(dir.join("llama.pid"));
    }
    state.incoming.take();
    state.inflight = None;
    true
}

fn read_stdout(stdout: std::process::ChildStdout, tx: mpsc::Sender<Result<String, String>>) {
    let mut stdout = std::io::BufReader::new(stdout);
    let mut line = String::new();
    loop {
        line.clear();
        match stdout.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {
                if tx.send(Ok(line.trim_end().to_string())).is_err() {
                    break;
                }
            }
            Err(err) => {
                let _ = tx.send(Err(err.to_string()));
                break;
            }
        }
    }
}

#[cfg(test)]
thread_local! {
    static TEST_ENGINE: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

fn engine_binary() -> Option<PathBuf> {
    #[cfg(test)]
    {
        let path = TEST_ENGINE.with(|slot| slot.borrow().clone());
        if let Some(path) = path {
            if path.is_file() {
                return Some(path);
            }
        }
    }
    if let Some(path) = std::env::var_os("SPIRAL_ENGINE") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Some(path);
        }
    }
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let name = format!("spiral-resume-engine{}", std::env::consts::EXE_SUFFIX);
    let candidate = dir.join(name);
    candidate.is_file().then_some(candidate)
}

fn kill_group(pid: u32) {
    #[cfg(unix)]
    unsafe {
        libc_kill(-(pid as i32), 9);
    }
    #[cfg(not(unix))]
    {
        let _ = pid;
    }
}

#[cfg(test)]
mod tests {
    use std::io::BufReader;
    use std::sync::Arc;

    use resume_proto::{every_call, Answer, FromEngine, ToEngine};

    use super::*;

    fn ready() -> Machine<ManualClock> {
        let mut machine = Machine::new(ManualClock::new());
        machine.hello();
        machine
    }

    /// A link whose engine is a sleeping process; the test plays the engine's two pipes.
    fn fake_engine() -> (
        Arc<Link>,
        mpsc::Sender<Result<String, String>>,
        BufReader<std::io::PipeReader>,
    ) {
        let link = Arc::new(Link::new());
        let child = Command::new("sleep")
            .arg("30")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let (tx, rx) = mpsc::channel();
        let (read, write) = std::io::pipe().unwrap();
        {
            let mut state = link.lock();
            state.machine.hello();
            state.child = Some(child);
            state.incoming = Some(rx);
        }
        *link.stdin.lock().expect("stdin") = Some(Box::new(write));
        (link, tx, BufReader::new(read))
    }

    fn engine_info(link: &Link) -> Result<Value, String> {
        link.dispatch(
            Path::new("."),
            true,
            &Call::EngineInfo {},
            |_| Ok(None),
            |_| {},
        )
    }

    fn line(message: &FromEngine) -> String {
        String::from_utf8(resume_proto::encode_from(message).unwrap()).unwrap()
    }

    fn next(read: &mut impl BufRead) -> ToEngine {
        let mut line = String::new();
        assert!(read.read_line(&mut line).unwrap() > 0, "the pipe closed");
        resume_proto::decode_to(line.trim_end()).unwrap()
    }

    #[test]
    fn only_a_download_outlives_leaving() {
        for call in every_call() {
            let mut machine = ready();
            assert!(machine.call(call.keeps_engine()).is_empty());
            let effects = machine.leave();
            if call.keeps_engine() {
                assert!(effects.is_empty(), "{call:?}");
                assert!(matches!(machine.phase(), Phase::Busy { .. }));
            } else {
                assert_eq!(effects, vec![Effect::Cancel, Effect::Shutdown]);
                assert!(matches!(machine.phase(), Phase::Stopped));
            }
        }
    }

    #[test]
    fn coming_back_does_not_stop_a_running_download() {
        let mut machine = ready();
        machine.call(true);
        assert!(machine.leave().is_empty());
        machine.activate();
        machine.clock_mut().advance(Duration::from_secs(6));
        assert!(machine.tick().is_empty());
        assert!(matches!(machine.phase(), Phase::Busy { .. }));
        machine.reply();
        machine.clock_mut().advance(IDLE);
        assert_eq!(machine.tick(), vec![Effect::Shutdown]);
    }

    #[test]
    fn waiting_before_the_first_call_is_not_a_crash() {
        let mut machine = Machine::new(ManualClock::new());
        machine.activate();
        machine.clock_mut().advance(Duration::from_secs(6));
        assert!(machine.tick().is_empty());
        assert_eq!(machine.call(false), vec![Effect::Spawn]);
        machine.hello();
        assert!(machine.child_exit().is_empty());
        assert_eq!(machine.call(false), vec![Effect::Spawn]);
    }

    #[test]
    fn a_bad_reply_leaves_the_engine_stopped() {
        let (link, tx, _read) = fake_engine();
        tx.send(Ok("not a frame".into())).unwrap();
        assert_eq!(engine_info(&link).unwrap_err(), BAD_REPLY);
        let state = link.lock();
        assert!(state.child.is_none());
        assert!(matches!(state.machine.phase(), Phase::Stopped));
    }

    #[test]
    fn idle_for_two_seconds_shuts_the_engine_down() {
        let mut machine = ready();
        machine.clock_mut().advance(Duration::from_millis(1_999));
        assert!(machine.tick().is_empty());
        assert!(matches!(machine.phase(), Phase::Idle));
        machine.clock_mut().advance(Duration::from_millis(1));
        assert_eq!(machine.tick(), vec![Effect::Shutdown]);
        assert!(matches!(machine.phase(), Phase::Stopped));
    }

    #[test]
    fn a_second_crash_within_ten_seconds_stops_the_engine() {
        let mut machine = ready();
        assert!(machine.child_exit().is_empty());
        let spawned = machine.call(false);
        assert_eq!(spawned, vec![Effect::Spawn]);
        let second = machine.child_exit();
        assert_eq!(second, vec![Effect::Tell(STOPPED)]);
        assert_eq!(machine.call(false), vec![Effect::Tell(STOPPED)]);
    }

    #[test]
    fn a_hard_stop_lifts_after_the_crash_window_and_on_the_next_entry() {
        let mut machine = ready();
        assert!(machine.child_exit().is_empty());
        machine.call(false);
        assert_eq!(machine.child_exit(), vec![Effect::Tell(STOPPED)]);
        machine.clock_mut().advance(CRASH_WINDOW);
        assert_eq!(machine.call(false), vec![Effect::Tell(STOPPED)]);
        machine.clock_mut().advance(Duration::from_millis(1));
        assert_eq!(machine.call(false), vec![Effect::Spawn]);

        let mut again = ready();
        again.child_exit();
        again.call(false);
        again.child_exit();
        again.activate();
        assert_eq!(again.call(false), vec![Effect::Spawn]);
    }

    #[test]
    fn thumbnail_files_must_stay_in_the_cache() {
        let ok = serde_json::json!({
            "thumbs": [{ "file": "cache/preview/thumb-a-0.svg" }, { "file": "" }]
        });
        assert!(check_cache_paths(&ok).is_ok());
        let escaped = serde_json::json!({ "thumbs": [{ "file": "cache/../resume.json" }] });
        assert!(check_cache_paths(&escaped).is_err());
        let prose =
            serde_json::json!({ "notes": ["cache/not-a-path"], "source": "cache/in the text" });
        assert!(check_cache_paths(&prose).is_ok());
    }

    #[test]
    fn a_hello_mismatch_is_the_reinstall_sentence() {
        assert_eq!(
            accept_hello(r#"{"v":1,"type":"hello","version":"1.0.0"}"#, "2.0.0").unwrap_err(),
            MISMATCH
        );
    }

    #[test]
    fn a_provider_answer_carries_the_key_and_never_prints_it() {
        let ask = line(&FromEngine::Ask {
            id: 4,
            question: resume_proto::Ask::ProviderKey {
                provider: ProviderId::Anthropic,
            },
        });
        let step = classify_line(
            &ask,
            4,
            &mut |_| Ok(Some("sk-test-secret".into())),
            &mut |_| {},
        )
        .unwrap();
        let LineStep::Write(answer) = step else {
            panic!("{step:?}");
        };
        assert!(!format!("{answer:?}").contains("sk-test-secret"));
        let ToEngine::Answer {
            id: 4,
            answer: Answer::ProviderKey { key },
        } = answer
        else {
            panic!("answer");
        };
        assert_eq!(key.as_deref(), Some("sk-test-secret"));
    }

    #[test]
    fn a_reply_outside_the_cache_or_for_another_request_is_rejected() {
        let escape = line(&FromEngine::reply(
            4,
            Ok(serde_json::json!({ "pages": ["cache/../resume.json"] })),
        ));
        let err = classify_line(&escape, 4, &mut |_| Ok(None), &mut |_| {}).unwrap_err();
        assert!(err.protocol);
        assert!(err.message.contains("cache"), "{err:?}");

        let other = line(&FromEngine::reply(9, Ok(Value::Null)));
        let err = classify_line(&other, 4, &mut |_| Ok(None), &mut |_| {}).unwrap_err();
        assert!(err.protocol);
        assert_eq!(err.message, BAD_REPLY);
    }

    #[test]
    fn poll_shuts_the_child_down_about_two_seconds_after_the_last_reply() {
        let link = Link::new();
        link.lock().machine.hello();
        let dir = tempfile::tempdir().unwrap();
        let mut child = Command::new("sleep")
            .arg("30")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let stdin = child.stdin.take().unwrap();
        drop(child.stdout.take());
        {
            let mut state = link.lock();
            state.child = Some(child);
            state.resume_dir = Some(dir.path().to_path_buf());
        }
        *link.stdin.lock().expect("stdin") = Some(Box::new(stdin));
        let started = Instant::now();
        loop {
            link.poll();
            if link.lock().child.is_none() {
                break;
            }
            if started.elapsed() > Duration::from_secs(4) {
                panic!("idle shutdown did not fire");
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let elapsed = started.elapsed();
        assert!(elapsed >= Duration::from_millis(1_500), "{elapsed:?}");
        assert!(elapsed < Duration::from_secs(4), "{elapsed:?}");
    }

    #[test]
    fn cancel_uses_the_request_that_is_running() {
        let link = Link::new();
        let (read, write) = std::io::pipe().unwrap();
        *link.stdin.lock().expect("stdin") = Some(Box::new(write));
        link.lock().inflight = Some(7);
        link.lock().next_id = 40;
        link.apply(&[Effect::Cancel]);
        match next(&mut BufReader::new(read)) {
            ToEngine::Cancel { id } => assert_eq!(id, 7),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn leave_returns_while_a_job_is_waiting() {
        let (link, _tx, mut read) = fake_engine();
        let worker_link = Arc::clone(&link);
        let worker = std::thread::spawn(move || engine_info(&worker_link));
        next(&mut read);
        let started = Instant::now();
        link.leave();
        assert!(
            started.elapsed() < Duration::from_millis(1_500),
            "{:?}",
            started.elapsed()
        );
        assert_eq!(worker.join().unwrap().unwrap_err(), STOPPED);
    }

    #[test]
    fn a_download_expires_when_it_goes_quiet_not_when_it_runs_long() {
        assert!(!exchange_expired(
            true,
            Duration::from_secs(50 * 60),
            Duration::from_secs(10)
        ));
        assert!(exchange_expired(
            true,
            Duration::from_secs(1),
            QUIET_LIMIT + Duration::from_secs(1)
        ));
        assert!(exchange_expired(
            false,
            REQUEST_LIMIT + Duration::from_secs(1),
            Duration::ZERO
        ));
        assert!(!exchange_expired(
            false,
            REQUEST_LIMIT,
            Duration::from_secs(50 * 60)
        ));
    }

    #[test]
    fn two_threads_can_dispatch_without_stopping_the_engine() {
        let (link, tx, mut read) = fake_engine();
        let engine = std::thread::spawn(move || {
            for _ in 0..2 {
                let ToEngine::Request { id, .. } = next(&mut read) else {
                    panic!("request");
                };
                let reply = FromEngine::reply(id, Ok(serde_json::json!({ "n": id })));
                tx.send(Ok(line(&reply))).unwrap();
            }
        });
        let mut workers = Vec::new();
        for _ in 0..2 {
            let worker_link = Arc::clone(&link);
            workers.push(std::thread::spawn(move || engine_info(&worker_link)));
        }
        let mut ids = Vec::new();
        for worker in workers {
            let body = worker.join().unwrap().expect("dispatch");
            ids.push(body["n"].as_u64().unwrap());
        }
        assert_eq!(ids.len(), 2);
        assert_ne!(ids[0], ids[1]);
        assert!(link
            .lock()
            .child
            .as_mut()
            .unwrap()
            .try_wait()
            .unwrap()
            .is_none());
        engine.join().unwrap();
        link.leave();
    }

    #[test]
    fn a_key_prompt_does_not_hold_stdin() {
        let (link, tx, mut read) = fake_engine();
        let worker_link = Arc::clone(&link);
        let worker = std::thread::spawn(move || {
            let held = Arc::clone(&worker_link);
            worker_link.dispatch(
                std::path::Path::new("."),
                true,
                &Call::EngineInfo {},
                move |_| {
                    assert!(
                        held.stdin.try_lock().is_ok(),
                        "stdin held during the key prompt"
                    );
                    Ok(Some("sk-test".into()))
                },
                |_| {},
            )
        });
        let ToEngine::Request { id, .. } = next(&mut read) else {
            panic!("request");
        };
        let ask = FromEngine::Ask {
            id,
            question: resume_proto::Ask::ProviderKey {
                provider: ProviderId::Anthropic,
            },
        };
        tx.send(Ok(line(&ask))).unwrap();
        let ToEngine::Answer { .. } = next(&mut read) else {
            panic!("answer");
        };
        let reply = FromEngine::reply(id, Ok(serde_json::json!({ "hasKey": true })));
        tx.send(Ok(line(&reply))).unwrap();
        assert_eq!(worker.join().unwrap().unwrap()["hasKey"], true);
        link.leave();
    }

    #[cfg(unix)]
    #[test]
    fn two_calls_start_one_engine() {
        let folder = tempfile::tempdir().unwrap();
        let dir = folder.path().to_path_buf();
        let script = dir.join("engine.py");
        let pidfile = dir.join("pids");
        let version = env!("CARGO_PKG_VERSION");
        std::fs::write(
            &script,
            format!(
                r#"#!/usr/bin/env python3
import json, os, sys
with open({pidfile:?}, "a") as handle:
    handle.write(str(os.getpid()) + "\n")
print(json.dumps({{"type": "hello", "version": {version:?}, "v": 1}}), flush=True)
while True:
    line = sys.stdin.readline()
    if not line:
        break
    line = line.strip()
    if not line:
        continue
    msg = json.loads(line)
    if msg.get("type") != "request":
        continue
    print(json.dumps({{"type": "reply", "id": msg["id"], "ok": True, "body": {{"n": msg["id"]}}, "v": 1}}), flush=True)
"#
            ),
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let link = Arc::new(Link::new());
        link.activate();
        let mut workers = Vec::new();
        for _ in 0..2 {
            let worker_link = Arc::clone(&link);
            let resume_dir = dir.clone();
            let engine = script.clone();
            workers.push(std::thread::spawn(move || {
                TEST_ENGINE.with(|slot| *slot.borrow_mut() = Some(engine));
                worker_link.dispatch(
                    &resume_dir,
                    true,
                    &Call::EngineInfo {},
                    |_| Ok(None),
                    |_| {},
                )
            }));
        }
        let mut ids = Vec::new();
        for worker in workers {
            let body = worker.join().unwrap().expect("dispatch");
            ids.push(body["n"].as_u64().unwrap());
        }
        assert_eq!(ids.len(), 2);
        assert_ne!(ids[0], ids[1]);
        let pids = std::fs::read_to_string(&pidfile).unwrap();
        let lines: Vec<_> = pids.lines().filter(|line| !line.is_empty()).collect();
        assert_eq!(lines.len(), 1, "{pids}");
        link.leave();
    }
}
