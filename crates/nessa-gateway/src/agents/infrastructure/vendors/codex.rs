//! How Codex itself reports being signed in.
//!
//! Codex keeps its sign-in in places OpenAI chose, and in more than one of
//! them: a credentials file under `CODEX_HOME`, and — where
//! `cli_auth_credentials_store` says so — the operating system's own credential
//! store. So the file is not the whole answer, and an absent file is not a
//! signed-out machine.
//!
//! An API key in *this server's* environment is not among them, however much it
//! looks like one. The app-server the adapter runs builds its authentication
//! with the environment key switched off, so the key is never read as a
//! credential: `codex login status` answers "not logged in" on a machine where
//! `CODEX_API_KEY` or `OPENAI_API_KEY` is the only thing set. Nessa still hands
//! those variables to the agent it starts, because they are the operator's to
//! set and a later Codex may want them, but it does not count them as a
//! sign-in — the launch would not agree.
//!
//! Which store is in use is Codex's own decision, made from its own
//! configuration, and reimplementing that decision here would be a copy of it
//! that goes stale. Codex is asked instead, through the same launch this server
//! would start it with.
//!
//! `local.rs` orchestrates: it decides the order sources are asked in and what
//! an unanswered source means. What makes a variable a credential and a file a
//! sign-in is the same for every agent and lives in `credentials.rs`. What is
//! true of Codex specifically is here.
//!
//! Nothing here reads a secret. Every question is whether a credential exists.
// A process adapter: it starts and holds subprocesses for a port its caller
// owns (scripts/workspace-lints.test.mjs lists it).
#![allow(clippy::disallowed_types)]

#[cfg(unix)]
use crate::timer::clock;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::ErrorKind;
#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::process::{Child, ExitStatus};
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::agents::application::ProbeFailure;
use crate::agents::infrastructure::local::AgentLaunchFiles;
use crate::agents::infrastructure::credentials;

/// What Codex names its credentials file inside its own directory. It holds an
/// API key or the tokens from a ChatGPT login, and either one starts Codex.
const CREDENTIALS_FILE: &str = "auth.json";

/// Where Codex would write its credentials file on this machine.
///
/// `CODEX_HOME` when it is set, because that is what Codex obeys; otherwise
/// `~/.codex`, its default. A host with neither leaves nowhere to look, which
/// the caller reports as a question it could not ask.
pub(in crate::agents) fn credentials_path() -> Option<PathBuf> {
    credentials::config_directory("CODEX_HOME", ".codex").map(|home| home.join(CREDENTIALS_FILE))
}

/// What the adapter's own command-line passthrough is asked.
///
/// `cli` hands the rest to the Codex executable the adapter would start for a
/// session — the one `CODEX_PATH` names, or the one bundled beside the adapter —
/// so this question is answered by exactly the Codex that would run, with
/// exactly the configuration it would read. Asking a `codex` found on `PATH`
/// instead would answer about a different installation than the one Nessa
/// launches, which is the mistake this exists to avoid.
const SIGN_IN_QUERY: [&str; 3] = ["cli", "login", "status"];

/// Codex's own answer that nothing is signed in. Anything else non-zero is the
/// tool failing rather than reporting, and is not read as a no.
const NOT_SIGNED_IN: i32 = 1;

/// How long Codex gets to answer before this probe stops waiting for it.
///
/// A local answer takes a quarter of a second; five is not a budget any real
/// answer needs, it is the point past which waiting is no longer producing one.
/// The wait is bounded at all because the credential store behind this question
/// can be a locked keychain, and a locked keychain does not fail quickly — it
/// can sit on an unlock prompt nobody is looking at, and an onboarding request
/// must not sit there with it.
const SIGN_IN_DEADLINE: Duration = Duration::from_secs(5);

/// Whether Codex itself says this machine is signed in to it.
///
/// Asked of Codex rather than of the filesystem, because the filesystem holds
/// only one of the places a Codex login can be: with
/// `cli_auth_credentials_store` set to `keyring`, a perfectly good login leaves
/// no `auth.json` at all, and a probe that read only the file would tell that
/// person to sign in to an account they are already signed in to.
///
/// `command` and `entry` are the launch this server is configured to start
/// Codex with, so the answer is about the installation Nessa would really use.
///
/// Output is discarded and only the exit status read: zero is signed in,
/// [`NOT_SIGNED_IN`] is Codex saying no, and every other ending — a tool that
/// could not start, one that failed, one that never finished and was killed —
/// is reported as a question this machine did not answer rather than as a
/// sign-in ruled out. Nothing here handles a credential; the answer is a status
/// code.
pub(in crate::agents) fn sign_in_status(
    command: &Path,
    entry: &Path,
    environment: &BTreeMap<OsString, OsString>,
) -> Result<bool, ProbeFailure> {
    let mut process = Command::new(command);
    #[cfg(unix)]
    {
        process.process_group(0);
    }
    let mut child = match process
        .arg(entry)
        .args(SIGN_IN_QUERY)
        // Asked under exactly the launch's environment, not this server's.
        // `CODEX_HOME` decides which account Codex reads and the session-bus
        // variables decide whether it can open a keyring at all, so inheriting
        // more than the launch passes would answer about an installation this
        // server cannot actually start.
        .env_clear()
        .envs(environment)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(child) => child,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return Err(ProbeFailure::NothingToAsk)
        }
        Err(_) => return Err(ProbeFailure::Unanswered),
    };
    #[cfg(unix)]
    let status = wait_status_group(&mut child, SIGN_IN_DEADLINE)?;
    #[cfg(not(unix))]
    let status = credentials::wait_or_kill(&mut child, SIGN_IN_DEADLINE);
    match status {
        Some(status) if status.success() => Ok(true),
        Some(status) if status.code() == Some(NOT_SIGNED_IN) => Ok(false),
        // A tool that failed, and a tool that never finished and was killed.
        Some(_) | None => Err(ProbeFailure::Unanswered),
    }
}

/// Whether Codex, asked through the launch this server would start it with,
/// says it is signed in.
///
/// Codex reports "nothing is signed in" and its launcher reports "I could
/// not start" with the same exit status, so an adapter that is not on this
/// machine would come back as a signed-out account. So there must be
/// something here to run before it is run, and the question is left unasked
/// when there is not.
pub(crate) fn sign_in(files: Option<&AgentLaunchFiles>) -> Result<bool, ProbeFailure> {
    let files = files.ok_or(ProbeFailure::NothingToAsk)?;
    let [entry] = files.paths.as_slice() else {
        return Err(ProbeFailure::NothingToAsk);
    };
    if !super::super::local::is_file(entry)? {
        return Err(ProbeFailure::NothingToAsk);
    }
    sign_in_status(&files.command, entry, &files.environment)
}

#[cfg(test)]
#[path = "../../../../tests/agents/codex.rs"]
mod tests;

/// Keep the root unreaped until signaling its restricted, non-detaching group.
/// WNOWAIT prevents the group ID being recycled before that single signal.
/// Unknown cleanup does not authorize release of a managed runtime.
#[cfg(unix)]
fn wait_status_group(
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
    // macOS may return EPERM for a group containing only its zombie root.
    // If waitid confirmed exit, reap it and judge the remaining group below.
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
