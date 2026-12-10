//! What a credentials file on disk is for any agent.
//!
//! Each agent decides *which* variables sign it in and *where* it writes its
//! file. What makes a variable a credential and a file a sign-in is the same
//! question whichever agent is asked, so it is answered once, here.
//!
//! Nothing here reads a secret. Every question is whether a credential exists.
// A process adapter: it starts and holds subprocesses for a port its caller
// owns (scripts/workspace-lints.test.mjs lists it).
#![allow(clippy::disallowed_types)]

use crate::timer::clock;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Child, ExitStatus};
use std::time::Duration;

use crate::agents::application::ProbeFailure;

/// The most of a credentials file this probe will ever read.
///
/// These files hold one small JSON object. A path that leads to something far
/// larger is not a credentials file this probe can honestly judge, and reading
/// it would let whatever wrote it choose how much memory the server spends.
const MAX_CREDENTIALS_BYTES: u64 = 64 * 1024;

/// Whether the agent that owns `path` has written a usable credentials file there.
///
/// Nessa does not define these files' formats — each vendor's own CLI writes
/// them — and there is no published schema to check against. So this asserts
/// only what is true of such a file whatever its schema is, and guesses at no
/// field name: inventing a required key would reject genuinely valid credentials
/// the day that key is renamed, which is a worse failure than the one being
/// fixed here.
///
/// What can be said with certainty:
///
/// - The file must be small. Its size is read before its bytes, and anything
///   past [`MAX_CREDENTIALS_BYTES`] is refused unread — a source that did not
///   answer rather than a sign-in ruled out.
/// - It must parse as JSON. A truncated or corrupted write is a real no, for
///   the same reason an empty file always was: the agent could not sign in with
///   it either.
/// - It must be a JSON *object* with at least one key. A bare string, array,
///   number, `true`, `null`, or an `{}` left behind by a crashed process
///   carries no credential, so each is a real no.
///
/// Anything past that is the vendor's business. A file that clears these checks
/// is reported as a sign-in without ever being interpreted.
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

/// A mark of the credentials file at `path` that changes when it is rewritten:
/// its modified time and length, never its contents.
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

/// Whether these bytes are a JSON object with something in it.
///
/// Parsed into an untyped [`serde_json::Value`] on purpose: a typed struct
/// would be a claim about a schema this repository does not know.
fn holds_a_credential(contents: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(contents)
        .ok()
        .and_then(|value| value.as_object().map(|fields| !fields.is_empty()))
        .unwrap_or(false)
}

/// The directory an agent keeps its own state in.
///
/// `variable` when the agent obeys one, because that is what the agent itself
/// obeys; otherwise `default` beneath this user's home. A host with neither
/// leaves nowhere to look, which the caller reports as a question it could not
/// ask rather than as a sign-in ruled out.
pub(in crate::agents) fn config_directory(variable: &str, default: &str) -> Option<PathBuf> {
    config_directory_in(|name| std::env::var_os(name), variable, default)
}

pub(in crate::agents) fn config_directory_in(
    lookup: impl Fn(&str) -> Option<std::ffi::OsString>,
    variable: &str,
    default: &str,
) -> Option<PathBuf> {
    let set = |name: &str| lookup(name).filter(|value| !value.is_empty());
    set(variable).map(PathBuf::from).or_else(|| {
        set(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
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

/// How often the waiting thread looks to see whether a tool has finished.
///
/// The standard library has no wait-with-deadline, so the wait is a poll. This
/// thread exists only to wait, so the cost is a wakeup every 20ms — short enough
/// that a healthy answer is still returned promptly, long enough that a wait to
/// the full deadline costs a few dozen wakeups rather than a spin.
#[cfg(any(test, target_os = "macos", not(unix)))]
const PROCESS_POLL_INTERVAL: Duration = Duration::from_millis(20);

/// Wait for `child` for at most `limit`, and kill it if that runs out.
///
/// `Command::status()` waits forever, which makes the caller's cost whatever the
/// child's cost happens to be. This puts a ceiling on it, and — the part that
/// matters — the ceiling is real: on expiry the child is killed *and reaped*, so
/// the process is gone rather than merely stopped being waited for. Abandoning
/// the wait instead would leave a request that looks bounded and a machine that
/// is not.
///
/// `None` means the child never answered within `limit` and was killed. Every
/// caller reports that as a question this machine did not answer.
///
/// Shared rather than each agent's own, because every sign-in this server asks
/// a vendor's own tool about needs the same ceiling for the same reason: the
/// credential stores behind those tools can block on an unlock prompt nobody is
/// looking at.
#[cfg(any(test, target_os = "macos", not(unix)))]
pub(in crate::agents) fn wait_or_kill(child: &mut Child, limit: Duration) -> Option<ExitStatus> {
    let deadline = clock::os::now() + limit;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status),
            // Still running, or this machine will not say: both are waited out,
            // and both end at the kill below rather than in an unbounded loop.
            Ok(None) => {}
            Err(_) => break,
        }
        let left = deadline.saturating_duration_since(clock::os::now());
        if left.is_zero() {
            break;
        }
        clock::os::sleep(PROCESS_POLL_INTERVAL.min(left));
    }
    // Kill *and* wait. Killing alone leaves a zombie holding a process table
    // entry for as long as this server runs.
    let _ = child.kill();
    let _ = child.wait();
    None
}

/// Keep the root unreaped until signaling its restricted, non-detaching group.
/// WNOWAIT prevents the group ID being recycled before that single signal.
/// Unknown cleanup does not authorize release of a managed runtime. macOS
/// may refuse the kill (EPERM) for a group holding only its zombie root; once
/// `waitid` confirmed the exit, the root is reaped and the rest of the group
/// judged after it.
#[cfg(unix)]
pub(in crate::agents) fn wait_status_group(
    child: &mut Child,
    limit: Duration,
) -> Result<Option<ExitStatus>, ProbeFailure> {
    let group = child.id();
    let deadline = clock::os::now() + limit;
    let answered = loop {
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
            return Err(ProbeFailure::CleanupUnconfirmed);
        }
        if unsafe { info.si_pid() } != 0 {
            break true;
        }
        if clock::os::now() >= deadline {
            break false;
        }
        clock::os::sleep(Duration::from_millis(20));
    };
    let killed = unsafe { libc::kill(-(group as i32), libc::SIGKILL) };
    if killed != 0
        && !answered
        && std::io::Error::last_os_error().raw_os_error() != Some(libc::ESRCH)
    {
        return Err(ProbeFailure::CleanupUnconfirmed);
    }
    let deadline = clock::os::now() + Duration::from_millis(500);
    let mut status = None;
    loop {
        if status.is_none() {
            status = child
                .try_wait()
                .map_err(|_| ProbeFailure::CleanupUnconfirmed)?;
        }
        let result = unsafe { libc::kill(-(group as i32), 0) };
        if status.is_some()
            && result == -1
            && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
        {
            return Ok(if answered { status } else { None });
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
