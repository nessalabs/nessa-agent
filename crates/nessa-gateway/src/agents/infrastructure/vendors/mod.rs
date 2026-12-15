//! Each agent's own gateway parts, and the one registry of them.

use std::collections::{BTreeMap, HashMap};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use super::local::AgentLaunchFiles;
use crate::agents::application::{CaptureRequest, ProbeFailure, SignInProvider};
use nessa_protocol::agents::AgentId;
use nessa_types::agents::launch::ShellVariableRole;
use nessa_types::agents::runtimes::{RuntimeNote, RuntimeNoteKind};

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

/// Where one agent's sign-in could be on this machine, resolved once.
///
/// Held as data rather than asked for on each call because none of it changes
/// while the server runs: this process's environment is fixed at start, and so
/// is where an agent keeps its file. Whether the file is *there* is asked every
/// time, which is the part a person can change by signing in.
/// Where one agent keeps its sign-in.
#[derive(Clone)]
pub(crate) struct SignIn {
    /// The agent's own credentials file.
    pub(crate) credentials: CredentialsFile,
    /// The agent's own account store, asked the agent's own way — a keychain
    /// item for one agent, the agent's own command-line status for another.
    /// `None` for an agent that keeps its sign-in nowhere but the two sources
    /// above: a source that does not exist for this agent is not a source that
    /// failed to answer.
    ///
    /// A keychain item is there to be read whether or not anything would be
    /// started; an agent that answers by running has nothing to ask.
    pub(crate) vendor_store: Option<VendorStore>,
    /// A mark of the vendor store's credential that changes when it is
    /// rewritten, for a store that has one.
    pub(crate) vendor_version: Option<fn() -> Option<String>>,
}

/// Where an agent writes its credentials file on this host.
#[derive(Clone)]
pub(crate) enum CredentialsFile {
    /// The agent keeps no credentials file, so there is no file to ask about.
    NotUsed,
    /// The agent keeps one, and this host has nowhere it could be (no home
    /// directory): a question that could not be asked.
    Nowhere,
    /// The agent keeps one at this path.
    At(PathBuf),
}

impl CredentialsFile {
    pub(crate) fn found(path: Option<PathBuf>) -> Self {
        path.map_or(Self::Nowhere, Self::At)
    }
}

/// Where every agent that keeps a sign-in of its own on this machine keeps it.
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

/// How an agent that signs in with a kept key asks for, and finds, the login
/// its own `terminal_sign_in` command makes, for when Nessa keeps no key.
#[derive(Clone, Copy)]
pub struct OwnSignIn {
    /// Whether the agent, run as the given launch, says it is signed in.
    pub status: fn(&AgentLaunchFiles) -> Result<bool, ProbeFailure>,
    /// The folder that login lives in under a launch's environment.
    pub folder: fn(&BTreeMap<OsString, OsString>) -> Option<PathBuf>,
}

/// The own login of `agent`, when it can run on one: exactly the agents whose
/// descriptor's `ApiKeyLaunch::own_sign_in` is set (a test pairs the two), on
/// a platform where a launch can link that login into its private home.
pub fn own_sign_in(agent: AgentId) -> Option<OwnSignIn> {
    (cfg!(unix) && agent == AgentId::KIRO).then_some(OwnSignIn {
        status: kiro::sign_in,
        folder: nessa_sdk::infrastructure::acp::vendors::kiro::sessions::data_folder,
    })
}

#[cfg(test)]
#[path = "../../../../tests/agents/runtime_notes.rs"]
mod runtime_notes_tests;
