use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::agents::application::ProbeFailure;
use crate::agents::infrastructure::credentials;
use crate::agents::infrastructure::local::AgentLaunchFiles;

pub(crate) mod provider;

const CREDENTIALS_FILE: &str = "auth.json";

pub(in crate::agents) fn credentials_path() -> Option<PathBuf> {
    credentials::config_directory(
        nessa_types::agents::vendors::codex::DESCRIPTOR
            .launch
            .account_home?,
        provider::CONFIG_FOLDER,
    )
    .map(|home| home.join(CREDENTIALS_FILE))
}

const SIGN_IN_QUERY: [&str; 3] = ["cli", "login", "status"];

const NOT_SIGNED_IN: i32 = 1;

pub(in crate::agents) fn sign_in_status(
    command: &Path,
    entry: &Path,
    environment: &BTreeMap<OsString, OsString>,
) -> Result<bool, ProbeFailure> {
    let entry = entry.to_str().ok_or(ProbeFailure::Unanswered)?;
    let [cli, login, status] = SIGN_IN_QUERY;
    credentials::ask_status(
        credentials::StatusQuery {
            agent: "codex",
            program: command,
            arguments: &[entry, cli, login, status],
            environment,
        },
        |code, _| match code {
            Some(0) => Ok(true),
            Some(NOT_SIGNED_IN) => Ok(false),
            _ => Err(ProbeFailure::Unanswered),
        },
    )
}

pub(crate) fn sign_in(files: Option<&AgentLaunchFiles>) -> Result<bool, ProbeFailure> {
    let files = files.ok_or(ProbeFailure::NothingToAsk)?;
    let asked = ask_codex(files);
    if !matches!(asked, Ok(false) | Err(ProbeFailure::NothingToAsk)) {
        return asked;
    }
    match provider::selected(&files.environment)? {
        Some(custom) if custom.usable(&files.environment) => Ok(true),
        _ => asked,
    }
}

fn ask_codex(files: &AgentLaunchFiles) -> Result<bool, ProbeFailure> {
    let [entry] = files.paths.as_slice() else {
        return Err(ProbeFailure::NothingToAsk);
    };
    if !super::super::local::is_file(entry)? {
        return Err(ProbeFailure::NothingToAsk);
    }
    sign_in_status(&files.command, entry, &files.environment)
}

#[cfg(test)]
#[path = "../../../../../tests/agents/codex.rs"]
mod tests;
