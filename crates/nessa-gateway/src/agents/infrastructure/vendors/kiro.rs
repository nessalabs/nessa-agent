//! How Kiro's own CLI reports being signed in, and where it keeps that login.
//!
//! `kiro-cli login` writes a login session into Kiro's own data folder, and
//! `kiro-cli whoami --format json` answers whether one is there. Nessa asks
//! the copy of Kiro it would launch, under that launch's environment, and
//! never reads the session itself.
//!
//! The exit status alone is not the answer: `whoami` exits 1 both when nobody
//! is signed in and when it fails. [`answer`] is the one table of what each
//! reply means (design/features/agents/kiro-sign-in.md, KIROSI-001).
#![allow(clippy::disallowed_types)]

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::io::{ErrorKind, Read};
#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::agents::application::ProbeFailure;
use crate::agents::infrastructure::credentials;
use crate::agents::infrastructure::local::AgentLaunchFiles;

/// What Kiro is asked.
const SIGN_IN_QUERY: [&str; 3] = ["whoami", "--format", "json"];

/// Kiro's own exit status for "nobody is signed in" (and for its failures).
const NOT_SIGNED_IN: i32 = 1;

/// How long Kiro gets to answer.
const SIGN_IN_DEADLINE: Duration = Duration::from_secs(5);

/// The most of Kiro's answer this probe reads.
const MAX_ANSWER_BYTES: u64 = 16 * 1024;

/// The folder Kiro keeps its data, and so its login, in.
const DATA_FOLDER: &str = "kiro-cli";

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
    #[cfg(unix)]
    let status = credentials::wait_status_group(&mut child, SIGN_IN_DEADLINE)?;
    #[cfg(not(unix))]
    let status = credentials::wait_or_kill(&mut child, SIGN_IN_DEADLINE);
    let mut output = Vec::new();
    if let Some(stdout) = child.stdout.take() {
        if stdout
            .take(MAX_ANSWER_BYTES)
            .read_to_end(&mut output)
            .is_err()
        {
            return Err(ProbeFailure::Unanswered);
        }
    }
    answer(status.and_then(|status| status.code()), &output)
}

/// Where Kiro keeps its data folder under `environment`, the launch's own:
/// the platform's local data folder beneath its `HOME`, or `XDG_DATA_HOME`
/// where the platform obeys it.
pub(crate) fn login_folder(environment: &BTreeMap<OsString, OsString>) -> Option<PathBuf> {
    let home = environment.get(OsStr::new("HOME")).map(PathBuf::from);
    let data = if cfg!(target_os = "macos") {
        home?.join("Library").join("Application Support")
    } else {
        match environment.get(OsStr::new("XDG_DATA_HOME")) {
            Some(data) if !data.is_empty() => PathBuf::from(data),
            _ => home?.join(".local").join("share"),
        }
    };
    data.is_absolute().then(|| data.join(DATA_FOLDER))
}

#[cfg(test)]
#[path = "../../../../tests/agents/kiro.rs"]
mod tests;
