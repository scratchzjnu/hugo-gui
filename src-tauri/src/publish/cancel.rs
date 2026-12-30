//! Publish cancellation: a run-scoped cancel flag plus a registry of running child
//! processes, so that pressing Cancel actually terminates the in-flight `sftp` /
//! `curl` / `git` child instead of waiting for the next file boundary.
//!
//! Semantics: `begin()` (called when a publish starts) clears the flag; `cancel()`
//! raises it and sends SIGTERM to every registered child; `run_capture()` refuses to
//! spawn once cancelled and reports the interruption as `io::ErrorKind::Interrupted`.

use std::io;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

static CANCELLED: AtomicBool = AtomicBool::new(false);
static ACTIVE: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// Start a new publish run: clear any previous cancellation.
pub fn begin() {
    CANCELLED.store(false, Ordering::SeqCst);
}

pub fn is_cancelled() -> bool {
    CANCELLED.load(Ordering::SeqCst)
}

/// Cancel the current run: raise the flag and terminate every registered child.
pub fn cancel() {
    CANCELLED.store(true, Ordering::SeqCst);
    let pids: Vec<u32> = ACTIVE.lock().map(|g| g.clone()).unwrap_or_default();
    for pid in pids {
        terminate(pid);
    }
}

/// Test helper: clear the flag without touching running children.
pub fn reset() {
    CANCELLED.store(false, Ordering::SeqCst);
}

pub fn active_count() -> usize {
    ACTIVE.lock().map(|g| g.len()).unwrap_or(0)
}

fn terminate(pid: u32) {
    let _ = Command::new("/bin/kill").args(["-TERM", &pid.to_string()]).status();
}

fn register(pid: u32) {
    if let Ok(mut g) = ACTIVE.lock() {
        g.push(pid);
    }
}

fn unregister(pid: u32) {
    if let Ok(mut g) = ACTIVE.lock() {
        g.retain(|p| *p != pid);
    }
}

/// Spawn and wait for a child while keeping it in the cancellation registry.
///
/// The child's stdout/stderr must be piped here, not left to the caller: `spawn()` alone
/// inherits the parent's stdio, and `wait_with_output()` on an un-piped child reports empty
/// stdout/stderr. Every caller (`git status --porcelain`, `git rev-parse HEAD`, sftp/curl
/// error text) reads those buffers, so forgetting this silently turned every captured
/// output into "" — the publish path believed there was nothing to commit, and error
/// messages lost curl's/sftp's explanation. stdin is /dev/null so no child can prompt.
pub fn run_capture(cmd: &mut Command) -> io::Result<Output> {
    use std::process::Stdio;
    if is_cancelled() {
        return Err(io::Error::new(io::ErrorKind::Interrupted, "publish cancelled"));
    }
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let child = cmd.spawn()?;
    let pid = child.id();
    register(pid);
    let res = child.wait_with_output();
    unregister(pid);
    res
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::MutexGuard;
    use std::time::{Duration, Instant};

    /// The flag and registry are process-wide; serialise these two tests.
    static TEST_LOCK: Mutex<()> = Mutex::new(());
    fn serial() -> MutexGuard<'static, ()> {
        TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[test]
    fn cancel_terminates_running_child() {
        let _g = serial();
        reset();
        assert_eq!(active_count(), 0);
        let handle = std::thread::spawn(|| {
            let mut cmd = Command::new("/bin/sleep");
            cmd.args(["30"]);
            run_capture(&mut cmd)
        });
        // Wait until the child is registered.
        let deadline = Instant::now() + Duration::from_secs(3);
        while active_count() == 0 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(active_count(), 1, "child should be registered");
        let started = Instant::now();
        cancel();
        let out = handle.join().unwrap().unwrap();
        assert!(!out.status.success(), "killed child must not report success");
        assert!(started.elapsed() < Duration::from_secs(3), "cancellation must not wait for the child's own timeout");
        reset();
        assert!(!is_cancelled());
    }

    #[test]
    fn run_capture_pipes_stdout_and_stderr() {
        // Regression: `spawn()` without piped stdio inherits the parent's fds and
        // `wait_with_output()` then returns empty buffers. Every caller reads stdout
        // (`git status --porcelain`, `git rev-parse HEAD`) or stderr (sftp/curl errors);
        // the bug made publish think there was nothing to commit and blanked error text.
        let _g = serial();
        reset();
        let mut cmd = Command::new("/bin/sh");
        cmd.args(["-c", "echo out-line; echo err-line >&2"]);
        let out = run_capture(&mut cmd).unwrap();
        assert!(out.status.success());
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "out-line");
        assert_eq!(String::from_utf8_lossy(&out.stderr).trim(), "err-line");
        reset();
    }

    #[test]
    fn run_capture_refuses_after_cancel_and_recovers_on_begin() {
        let _g = serial();
        cancel();
        let mut cmd = Command::new("/bin/echo");
        cmd.arg("x");
        let err = run_capture(&mut cmd).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::Interrupted);
        begin();
        assert!(!is_cancelled());
        let mut ok = Command::new("/bin/echo");
        ok.arg("x");
        assert!(run_capture(&mut ok).unwrap().status.success());
        assert_eq!(active_count(), 0);
    }
}
