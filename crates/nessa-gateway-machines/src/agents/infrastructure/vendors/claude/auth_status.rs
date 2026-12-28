use std::path::PathBuf;

use crate::agents::application::ProbeFailure;
use crate::agents::infrastructure::credentials;
use crate::agents::infrastructure::local::AgentLaunchFiles;

const STATUS_QUERY: [&str; 3] = ["auth", "status", "--json"];
const NOT_SIGNED_IN: i32 = 1;
const THIRD_PARTY: &str = "third_party";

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

pub(in crate::agents) fn provider_answer(
    code: Option<i32>,
    output: &[u8],
) -> Result<bool, ProbeFailure> {
    let method = serde_json::from_slice::<serde_json::Value>(output)
        .ok()
        .and_then(|reply| {
            reply
                .get("authMethod")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned)
        });
    match (code, method) {
        (Some(0 | NOT_SIGNED_IN), Some(method)) => Ok(method == THIRD_PARTY),
        _ => Err(ProbeFailure::Unanswered),
    }
}

pub(in crate::agents) fn third_party(
    program: &std::path::Path,
    launch: &std::collections::BTreeMap<std::ffi::OsString, std::ffi::OsString>,
) -> Result<bool, ProbeFailure> {
    credentials::ask_status(
        credentials::StatusQuery {
            agent: "claude",
            program,
            arguments: &STATUS_QUERY,
            environment: launch,
        },
        provider_answer,
    )
}

#[cfg(test)]
#[path = "../../../../../tests/agents/claude_auth_status.rs"]
mod tests;
