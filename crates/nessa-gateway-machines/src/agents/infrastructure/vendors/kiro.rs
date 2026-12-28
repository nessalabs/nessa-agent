use crate::agents::application::ProbeFailure;
use crate::agents::infrastructure::credentials;
use crate::agents::infrastructure::local::AgentLaunchFiles;

const SIGN_IN_QUERY: [&str; 3] = ["whoami", "--format", "json"];

const NOT_SIGNED_IN: i32 = 1;

pub(in crate::agents) fn answer(code: Option<i32>, output: &[u8]) -> Result<bool, ProbeFailure> {
    let Some(mut fields) = reply(output) else {
        return Err(ProbeFailure::Unanswered);
    };
    let account = fields.remove("account");
    let account_type = fields.remove("accountType");
    match (code, account, account_type) {
        (Some(0), Some(account), _) if !account.is_null() => Ok(true),
        (Some(0), None, Some(serde_json::Value::String(kind))) if !kind.trim().is_empty() => {
            Ok(true)
        }
        (Some(NOT_SIGNED_IN), Some(serde_json::Value::Null), None) => Ok(false),
        _ => Err(ProbeFailure::Unanswered),
    }
}

fn reply(output: &[u8]) -> Option<serde_json::Map<String, serde_json::Value>> {
    let object = |bytes: &[u8]| match serde_json::from_slice::<serde_json::Value>(bytes) {
        Ok(serde_json::Value::Object(fields)) => Some(fields),
        _ => None,
    };
    object(output).or_else(|| {
        let first = output
            .split(|byte| *byte == b'\n')
            .find(|line| !line.trim_ascii().is_empty())?;
        object(first)
    })
}

pub(crate) fn sign_in(files: &AgentLaunchFiles) -> Result<bool, ProbeFailure> {
    credentials::ask_status(
        credentials::StatusQuery {
            agent: "kiro",
            program: &files.command,
            arguments: &SIGN_IN_QUERY,
            environment: &files.environment,
        },
        answer,
    )
}

#[cfg(test)]
#[path = "../../../../tests/agents/kiro.rs"]
mod tests;
