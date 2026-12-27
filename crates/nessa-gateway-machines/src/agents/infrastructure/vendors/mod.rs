use std::collections::{BTreeMap, HashMap};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use super::local::AgentLaunchFiles;
use crate::agents::application::{CaptureRequest, ProbeFailure, SignInProvider};
use nessa_types::agents::launch::ShellVariableRole;
use nessa_types::agents::runtimes::{RuntimeNote, RuntimeNoteKind};
use nessa_types::agents::AgentId;

pub(crate) mod antigravity;
pub(crate) mod claude;
pub(crate) mod codex;
pub(crate) mod keychain;
pub(crate) mod kiro;

pub use claude::settings::UserSettings;

pub fn account_folder(agent: AgentId, process: &BTreeMap<OsString, OsString>) -> Option<PathBuf> {
    match agent {
        AgentId::CLAUDE => claude::settings::account_folder(process),
        AgentId::CODEX => codex::provider::account_folder(process),
        _ => None,
    }
}

pub fn account_settings(
    agent: AgentId,
    process: &BTreeMap<OsString, OsString>,
) -> Option<UserSettings> {
    match agent {
        AgentId::CLAUDE => {
            account_folder(agent, process).map(|folder| claude::settings::user_settings(&folder))
        }
        _ => None,
    }
}

pub fn runtime_notes(
    agent: AgentId,
    launch: &BTreeMap<OsString, OsString>,
    shell_credentials: &[String],
) -> Vec<RuntimeNote> {
    let settings = account_settings(agent, launch).unwrap_or_default();
    let model = match agent {
        AgentId::CLAUDE => Some(claude::settings::MODEL_VARIABLE),
        _ => None,
    }
    .filter(|variable| settings.env.contains_key(*variable))
    .map(|variable| RuntimeNote {
        kind: RuntimeNoteKind::ModelInSettings,
        names: vec![variable.to_owned()],
    });
    let owned = CaptureRequest::for_agents([agent]);
    let shell_only: Vec<String> = shell_credentials
        .iter()
        .filter(|name| owned.role(name) == Some(ShellVariableRole::Credential))
        .filter(|name| !settings.env.contains_key(name.as_str()))
        .filter(|name| !launch.contains_key(OsStr::new(name.as_str())))
        .cloned()
        .collect();
    let credentials = if shell_only.is_empty() {
        None
    } else {
        Some(RuntimeNote {
            kind: RuntimeNoteKind::CredentialsInShell,
            names: shell_only,
        })
    };
    model.into_iter().chain(credentials).collect()
}

pub fn sign_in_provider(
    agent: AgentId,
    program: Option<&Path>,
    launch: &BTreeMap<OsString, OsString>,
) -> SignInProvider {
    let third_party = match agent {
        AgentId::CLAUDE => program.map_or(Err(ProbeFailure::NothingToAsk), |program| {
            claude::auth_status::third_party(program, launch)
        }),
        AgentId::CODEX => codex::provider::selected(launch).map(|selected| selected.is_some()),
        _ => Ok(false),
    };
    match third_party {
        Ok(true) => SignInProvider::ThirdParty,
        Ok(false) => SignInProvider::Own,
        Err(_) => SignInProvider::Unknown,
    }
}

pub fn provider_credentials(
    agent: AgentId,
    process: &BTreeMap<OsString, OsString>,
    lookup: impl Fn(&str) -> Option<OsString>,
) -> BTreeMap<OsString, OsString> {
    match agent {
        AgentId::CODEX => codex::provider::credentials(process, lookup),
        _ => BTreeMap::new(),
    }
}

pub(crate) type VendorStore = fn(Option<&AgentLaunchFiles>) -> Result<bool, ProbeFailure>;

#[derive(Clone)]
pub(crate) struct SignIn {
    pub(crate) credentials: CredentialsFile,
    pub(crate) vendor_store: Option<VendorStore>,
    pub(crate) vendor_version: Option<fn() -> Option<String>>,
}

#[derive(Clone)]
pub(crate) enum CredentialsFile {
    NotUsed,
    Nowhere,
    At(PathBuf),
}

impl CredentialsFile {
    pub(crate) fn found(path: Option<PathBuf>) -> Self {
        path.map_or(Self::Nowhere, Self::At)
    }
}

pub(crate) fn sign_ins() -> HashMap<AgentId, SignIn> {
    HashMap::from([
        (
            AgentId::CLAUDE,
            SignIn {
                credentials: CredentialsFile::found(claude::probe::credentials_path()),
                vendor_store: Some(claude::probe::sign_in),
                vendor_version: Some(claude::probe::keychain_version),
            },
        ),
        (
            AgentId::CODEX,
            SignIn {
                credentials: CredentialsFile::found(codex::credentials_path()),
                vendor_store: Some(codex::sign_in),
                vendor_version: Some(codex::provider::sign_in_version),
            },
        ),
        (
            AgentId::ANTIGRAVITY,
            SignIn {
                credentials: CredentialsFile::NotUsed,
                vendor_store: Some(|_| antigravity::sign_in()),
                vendor_version: Some(antigravity::version),
            },
        ),
    ])
}

pub type OwnSignInStatus = fn(&AgentLaunchFiles) -> Result<bool, ProbeFailure>;

pub fn own_sign_in(agent: AgentId) -> Option<OwnSignInStatus> {
    (cfg!(unix) && agent == AgentId::KIRO).then_some(kiro::sign_in)
}

#[cfg(test)]
#[path = "../../../../tests/agents/runtime_notes.rs"]
mod runtime_notes_tests;
