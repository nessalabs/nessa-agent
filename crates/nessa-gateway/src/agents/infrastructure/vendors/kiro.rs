//! How Kiro's own CLI reports being signed in, and where it keeps that login.
//!
//! `kiro-cli login` writes a login session into Kiro's own data folder, and
//! `kiro-cli whoami --format json` answers whether one is there. Nessa asks
//! the copy of Kiro it would launch, under that launch's environment as Kiro
//! is asked about its login (`login_environment`), and never reads the
//! session itself.
//!
//! The exit status alone is not the answer: `whoami` exits 1 both when nobody
//! is signed in and when it fails. [`answer`] is the one table of what each
//! reply means (design/features/agents/kiro-sign-in.md, KIROSI-001).
#![allow(clippy::disallowed_types)]

use std::io::{ErrorKind, Read};
#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::Duration;

use nessa_sdk::infrastructure::acp::vendors::kiro::sessions::login_environment;

use crate::agents::application::ProbeFailure;
use crate::agents::infrastructure::credentials;
use crate::agents::infrastructure::local::AgentLaunchFiles;

/// What Kiro is asked.
const SIGN_IN_QUERY: [&str; 3] = ["whoami", "--format", "json"];

/// Kiro's own exit status for "nobody is signed in" (and for its failures).
const NOT_SIGNED_IN: i32 = 1;

/// How long Kiro gets to answer.
const SIGN_IN_DEADLINE: Duration = Duration::from_secs(5);

/// How long Kiro's answer may still take to read once it has exited. A
/// helper it left running in a session of its own may hold its output open;
/// past this grace that is a process of the probe still alive, so its
/// cleanup is unconfirmed.
const READ_GRACE: Duration = Duration::from_secs(1);

/// The most of Kiro's answer this probe reads.
const MAX_ANSWER_BYTES: u64 = 16 * 1024;

/// What one reply from `whoami` means: `code` is its exit status, `None`
/// when it never finished, and `output` what it printed.
pub(in crate::agents) fn answer(code: Option<i32>, output: &[u8]) -> Result<bool, ProbeFailure> {
    let account = serde_json::from_slice::<serde_json::Value>(output)
        .ok()
        .and_then(|reply| match reply {
            serde_json::Value::Object(mut fields) => fields.remove("account"),
            _ => None,
        });
    match (code, account) {
        (Some(0), Some(account)) if !account.is_null() => Ok(true),
        (Some(NOT_SIGNED_IN), Some(serde_json::Value::Null)) => Ok(false),
        _ => Err(ProbeFailure::Unanswered),
    }
}

/// Whether the Kiro this server would launch says it is signed in.
pub(crate) fn sign_in(files: &AgentLaunchFiles) -> Result<bool, ProbeFailure> {
    let mut process = Command::new(&files.command);
    #[cfg(unix)]
    {
        process.process_group(0);
    }
    let mut child = match process
        .args(SIGN_IN_QUERY)
        .env_clear()
        .envs(login_environment(&files.environment))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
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
            stdout.take(MAX_ANSWER_BYTES).read_to_end(&mut output)
        });
        let _ = read.send(finished.map(|_| output));
    });
    #[cfg(unix)]
    let status = credentials::wait_status_group(&mut child, SIGN_IN_DEADLINE)?;
    #[cfg(not(unix))]
    let status = credentials::wait_or_kill(&mut child, SIGN_IN_DEADLINE);
    match output.recv_timeout(READ_GRACE) {
        Ok(Ok(output)) => answer(status.and_then(|status| status.code()), &output),
        Ok(Err(_)) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
            Err(ProbeFailure::Unanswered)
        }
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
            tracing::warn!(
                "Kiro's sign-in check left a process holding its output; its login is not asked again until Nessa restarts"
            );
            Err(ProbeFailure::CleanupUnconfirmed)
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/agents/kiro.rs"]
mod tests;
