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
use nessa_sdk::infrastructure::acp::vendors::kiro::sessions::login_environment;

use crate::agents::application::ProbeFailure;
use crate::agents::infrastructure::credentials;
use crate::agents::infrastructure::local::AgentLaunchFiles;

/// What Kiro is asked.
const SIGN_IN_QUERY: [&str; 3] = ["whoami", "--format", "json"];

/// Kiro's own exit status for "nobody is signed in" (and for its failures).
const NOT_SIGNED_IN: i32 = 1;

/// What one reply from `whoami` means: `code` is its exit status, `None`
/// when it never finished, and `output` what it printed.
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

/// Whether the Kiro this server would launch says it is signed in.
pub(crate) fn sign_in(files: &AgentLaunchFiles) -> Result<bool, ProbeFailure> {
    credentials::ask_status(
        credentials::StatusQuery {
            agent: "kiro",
            program: &files.command,
            arguments: &SIGN_IN_QUERY,
            environment: &login_environment(&files.environment),
        },
        answer,
    )
}

#[cfg(test)]
#[path = "../../../../tests/agents/kiro.rs"]
mod tests;
