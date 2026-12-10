use std::path::PathBuf;

use crate::agents::application::ProbeFailure;
use crate::agents::infrastructure::credentials;
use crate::agents::infrastructure::local::AgentLaunchFiles;

const STATUS_QUERY: [&str; 3] = ["auth", "status", "--json"];
const NOT_SIGNED_IN: i32 = 1;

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
    credentials::ask_status(
        credentials::StatusQuery {
            agent: "claude",
            program: &program,
            arguments: &STATUS_QUERY,
            environment: &files.environment,
        },
        answer,
    )
}

#[cfg(test)]
#[path = "../../../../../tests/agents/claude_auth_status.rs"]
mod tests;
