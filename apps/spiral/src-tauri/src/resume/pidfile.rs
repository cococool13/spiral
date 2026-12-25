use std::path::Path;

use resume_proto::{live_matches, may_signal, parse_pid};

pub fn reap_stale(pidfile: &Path, expected: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(pidfile) else {
        return false;
    };
    let live = parse_pid(&text).filter(|record| {
        may_signal(record.pid) && live_matches(record.pid as u32, expected, record.started)
    });
    let killed = live
        .as_ref()
        .is_some_and(|record| kill_pid(record.pid as i32));
    if killed || live.is_none() {
        let _ = std::fs::remove_file(pidfile);
    }
    killed
}

fn kill_pid(pid: i32) -> bool {
    #[cfg(unix)]
    {
        let rc = unsafe { libc_kill(pid, 9) };
        rc == 0
    }
    #[cfg(windows)]
    {
        const TERMINATE: u32 = 0x0001;
        let handle = unsafe { OpenProcess(TERMINATE, 0, pid as u32) };
        if handle.is_null() {
            return false;
        }
        let ok = unsafe { TerminateProcess(handle, 1) } != 0;
        unsafe { CloseHandle(handle) };
        ok
    }
}

#[cfg(unix)]
unsafe extern "C" {
    #[link_name = "kill"]
    pub(super) fn libc_kill(pid: i32, sig: i32) -> i32;
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut core::ffi::c_void;
    fn TerminateProcess(handle: *mut core::ffi::c_void, code: u32) -> i32;
    fn CloseHandle(handle: *mut core::ffi::c_void) -> i32;
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn reap_does_not_signal_a_process_whose_executable_differs() {
        let mut child = std::process::Command::new("/bin/sleep")
            .arg("30")
            .spawn()
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let expected = dir.path().join("spiral-resume-engine");
        let record = resume_proto::format_pid(child.id(), &expected);
        let file = dir.path().join("engine.pid");
        std::fs::write(&file, record).unwrap();
        assert!(!reap_stale(&file, &expected));
        assert!(child.try_wait().unwrap().is_none());
        let _ = child.kill();
        let _ = child.wait();
    }
}
