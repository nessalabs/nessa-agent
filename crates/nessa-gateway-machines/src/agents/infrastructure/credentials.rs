#![allow(clippy::disallowed_types)]

use nessa_timer::clock;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Child, ExitStatus};
use std::time::Duration;

use crate::agents::application::ProbeFailure;

const MAX_CREDENTIALS_BYTES: u64 = 64 * 1024;

pub(in crate::agents) fn credentials_file(path: &Path) -> Result<bool, ProbeFailure> {
    match path.metadata() {
        Ok(file) if file.len() == 0 => Ok(false),
        Ok(file) if file.len() > MAX_CREDENTIALS_BYTES => Err(ProbeFailure::Unanswered),
        Ok(_) => match std::fs::read_to_string(path) {
            Ok(contents) => Ok(holds_a_credential(&contents)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
            Err(_) => Err(ProbeFailure::Unanswered),
        },
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(_) => Err(ProbeFailure::Unanswered),
    }
}

pub(in crate::agents) fn file_version(path: &Path) -> Option<String> {
    let file = path.metadata().ok()?;
    let modified = file
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_nanos();
    Some(format!("{modified}:{}", file.len()))
}

fn holds_a_credential(contents: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(contents)
        .ok()
        .and_then(|value| value.as_object().map(|fields| !fields.is_empty()))
        .unwrap_or(false)
}

pub(in crate::agents) fn config_directory(variable: &str, default: &str) -> Option<PathBuf> {
    config_directory_in(|name| std::env::var_os(name), variable, default)
}

pub(in crate::agents) fn config_directory_in(
    lookup: impl Fn(&str) -> Option<std::ffi::OsString>,
    variable: &str,
    default: &str,
) -> Option<PathBuf> {
    lookup(variable).map(PathBuf::from).or_else(|| {
        lookup(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
            .map(|home| PathBuf::from(home).join(default))
    })
}

pub(in crate::agents) fn read_capped(
    path: &Path,
    cap: u64,
) -> Result<Option<String>, ProbeFailure> {
    use std::io::Read;
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(ProbeFailure::Unanswered),
    };
    let metadata = file.metadata().map_err(|_| ProbeFailure::Unanswered)?;
    if !metadata.is_file() {
        return Ok(None);
    }
    let mut text = String::new();
    file.take(cap + 1)
        .read_to_string(&mut text)
        .map_err(|_| ProbeFailure::Unanswered)?;
    if text.len() as u64 > cap {
        return Err(ProbeFailure::Unanswered);
    }
    Ok(Some(text))
}

#[cfg(any(test, target_os = "macos", not(unix)))]
const PROCESS_POLL_INTERVAL: Duration = Duration::from_millis(20);

#[cfg(any(test, target_os = "macos", not(unix)))]
pub(in crate::agents) fn wait_or_kill(child: &mut Child, limit: Duration) -> Option<ExitStatus> {
    let deadline = clock::os::now() + limit;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status),
            Ok(None) => {}
            Err(_) => break,
        }
        let left = deadline.saturating_duration_since(clock::os::now());
        if left.is_zero() {
            break;
        }
        clock::os::sleep(PROCESS_POLL_INTERVAL.min(left));
    }
    let _ = child.kill();
    let _ = child.wait();
    None
}

#[cfg(unix)]
fn valid_process_group(group: u32) -> Option<libc::pid_t> {
    (group > 1 && group <= i32::MAX as u32).then_some(group as libc::pid_t)
}

#[cfg(unix)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WaitPoll {
    Exited,
    StillRunning,
    Interrupted,
    Failed,
}

#[cfg(unix)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WaitOutcome {
    Exited,
    TimedOut,
    Failed,
}

#[cfg(unix)]
fn poll_waitid(group: u32) -> WaitPoll {
    let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
    let result = unsafe {
        libc::waitid(
            libc::P_PID,
            group,
            &mut info,
            libc::WEXITED | libc::WNOWAIT | libc::WNOHANG,
        )
    };
    if result != 0 {
        if std::io::Error::last_os_error().raw_os_error() == Some(libc::EINTR) {
            WaitPoll::Interrupted
        } else {
            WaitPoll::Failed
        }
    } else if unsafe { info.si_pid() } != 0 {
        WaitPoll::Exited
    } else {
        WaitPoll::StillRunning
    }
}

#[cfg(unix)]
pub(in crate::agents) fn wait_status_group(
    child: &mut Child,
    limit: Duration,
) -> Result<Option<ExitStatus>, ProbeFailure> {
    wait_status_group_with(child, limit, poll_waitid)
}

#[cfg(unix)]
fn wait_status_group_with(
    child: &mut Child,
    limit: Duration,
    mut poll: impl FnMut(u32) -> WaitPoll,
) -> Result<Option<ExitStatus>, ProbeFailure> {
    let group = child.id();
    let Some(pgid) = valid_process_group(group) else {
        let _ = child.kill();
        let _ = child.wait();
        return Err(ProbeFailure::CleanupUnconfirmed);
    };
    let deadline = clock::os::now() + limit;
    let outcome = loop {
        match poll(group) {
            WaitPoll::Exited => break WaitOutcome::Exited,
            WaitPoll::Interrupted => continue,
            WaitPoll::Failed => break WaitOutcome::Failed,
            WaitPoll::StillRunning => {}
        }
        if clock::os::now() >= deadline {
            break WaitOutcome::TimedOut;
        }
        clock::os::sleep(Duration::from_millis(20));
    };
    let killed = unsafe { libc::kill(-pgid, libc::SIGKILL) };
    let kill_failed = killed != 0
        && !matches!(outcome, WaitOutcome::Exited)
        && std::io::Error::last_os_error().raw_os_error() != Some(libc::ESRCH);
    if kill_failed {
        let _ = child.kill();
    }
    let deadline = clock::os::now() + Duration::from_millis(500);
    let mut status = None;
    let mut wait_failed = false;
    loop {
        if status.is_none() {
            match child.try_wait() {
                Ok(found) => status = found,
                Err(_) => wait_failed = true,
            }
        }
        let result = unsafe { libc::kill(-pgid, 0) };
        if status.is_some()
            && result == -1
            && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
        {
            if matches!(outcome, WaitOutcome::Failed) || kill_failed || wait_failed {
                return Err(ProbeFailure::CleanupUnconfirmed);
            }
            return Ok(if matches!(outcome, WaitOutcome::Exited) {
                status
            } else {
                None
            });
        }
        if clock::os::now() >= deadline {
            return Err(ProbeFailure::CleanupUnconfirmed);
        }
        clock::os::sleep(Duration::from_millis(20));
    }
}

const STATUS_DEADLINE: Duration = Duration::from_secs(5);
const STATUS_READ_GRACE: Duration = Duration::from_secs(1);
const MAX_STATUS_BYTES: u64 = 16 * 1024;

pub(in crate::agents) struct StatusQuery<'a> {
    pub agent: &'a str,
    pub program: &'a Path,
    pub arguments: &'a [&'a str],
    pub environment: &'a std::collections::BTreeMap<std::ffi::OsString, std::ffi::OsString>,
}

pub(in crate::agents) fn ask_status(
    query: StatusQuery<'_>,
    answer: impl FnOnce(Option<i32>, &[u8]) -> Result<bool, ProbeFailure>,
) -> Result<bool, ProbeFailure> {
    use std::io::Read;
    #[cfg(unix)]
    use std::os::unix::process::CommandExt;
    let mut process = std::process::Command::new(query.program);
    #[cfg(unix)]
    {
        process.process_group(0);
    }
    let mut child = match process
        .args(query.arguments)
        .env_clear()
        .envs(query.environment)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
    {
        Ok(child) => child,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return Err(ProbeFailure::NothingToAsk)
        }
        Err(_) => return Err(ProbeFailure::Unanswered),
    };
    let stdout = child.stdout.take();
    let (read, output) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let mut output = Vec::new();
        let finished = stdout.map_or(Ok(0), |stdout| {
            stdout.take(MAX_STATUS_BYTES).read_to_end(&mut output)
        });
        let _ = read.send(finished.map(|_| output));
    });
    #[cfg(unix)]
    let status = wait_status_group(&mut child, STATUS_DEADLINE)?;
    #[cfg(not(unix))]
    let status = wait_or_kill(&mut child, STATUS_DEADLINE);
    match output.recv_timeout(STATUS_READ_GRACE) {
        Ok(Ok(output)) => answer(status.and_then(|status| status.code()), &output),
        Ok(Err(_)) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
            Err(ProbeFailure::Unanswered)
        }
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
            tracing::warn!(
                agent = query.agent,
                "a sign-in check left a process holding its output; its login is not asked again until Nessa restarts"
            );
            Err(ProbeFailure::CleanupUnconfirmed)
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/agents/credentials.rs"]
mod tests;
