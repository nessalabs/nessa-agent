#![allow(clippy::disallowed_types)]

use std::io::{ErrorKind, Read};
#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::agents::application::ProbeFailure;
use crate::agents::infrastructure::credentials;
use crate::agents::infrastructure::local::AgentLaunchFiles;

const STATUS_QUERY: [&str; 3] = ["auth", "status", "--json"];
const NOT_SIGNED_IN: i32 = 1;
const STATUS_DEADLINE: Duration = Duration::from_secs(5);
const READ_GRACE: Duration = Duration::from_secs(1);
const MAX_ANSWER_BYTES: u64 = 16 * 1024;

pub(in crate::agents) fn answer(code: Option<i32>, output: &[u8]) -> Result<bool, ProbeFailure> {
    let logged_in = serde_json::from_slice::<serde_json::Value>(output)
        .ok()
        .and_then(|reply| reply.get("loggedIn").and_then(serde_json::Value::as_bool));
    match (code, logged_in) {
        (Some(0), Some(true)) => Ok(true),
        (Some(NOT_SIGNED_IN), Some(false)) => Ok(false),
        _ => Err(ProbeFailure::Unanswered),
    }
}

pub(in crate::agents) fn program(files: &AgentLaunchFiles) -> Option<PathBuf> {
    let variable = nessa_types::agents::vendors::claude::DESCRIPTOR
        .launch
        .bundled
        .as_ref()?
        .executable_variable;
    files
        .environment
        .get(std::ffi::OsStr::new(variable))
        .map(PathBuf::from)
        .filter(|program| program.is_absolute())
}

pub(in crate::agents) fn signed_in(files: &AgentLaunchFiles) -> Result<bool, ProbeFailure> {
    let program = program(files).ok_or(ProbeFailure::NothingToAsk)?;
    let mut process = Command::new(&program);
    #[cfg(unix)]
    {
        process.process_group(0);
    }
    let mut child = match process
        .args(STATUS_QUERY)
        .env_clear()
        .envs(&files.environment)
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
    let status = credentials::wait_status_group(&mut child, STATUS_DEADLINE)?;
    #[cfg(not(unix))]
    let status = credentials::wait_or_kill(&mut child, STATUS_DEADLINE);
    match output.recv_timeout(READ_GRACE) {
        Ok(Ok(output)) => answer(status.and_then(|status| status.code()), &output),
        Ok(Err(_)) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
            Err(ProbeFailure::Unanswered)
        }
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
            tracing::warn!(
                "Claude's sign-in check left a process holding its output; its login is not asked again until Nessa restarts"
            );
            Err(ProbeFailure::CleanupUnconfirmed)
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/agents/claude_auth_status.rs"]
mod tests;
