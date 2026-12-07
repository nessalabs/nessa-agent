//! Each agent's own gateway parts, and the one registry of them.

use std::collections::HashMap;
use std::path::PathBuf;

use super::local::AgentLaunchFiles;
use crate::agents::application::ProbeFailure;
use nessa_protocol::agents::AgentId;

pub(crate) mod claude;
pub(crate) mod codex;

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
    /// The agent's own credentials file, when this host has somewhere to look.
    pub(crate) credentials: Option<PathBuf>,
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

/// The machine this server is running on.
///
/// Everything it needs from the environment is resolved once, where
/// dependencies are chosen, and held as data. Nothing here reads a secret: the
/// questions are whether a credential exists, never what it is.
///
/// What is true of one agent specifically — the name of its keychain item,
/// where it writes a credentials file, which variables sign it in — belongs to
/// that agent's own module. This type owns the order those sources are asked in
/// and what an unanswered source means, which is the same for any agent.

/// Where every agent that keeps a sign-in of its own on this machine keeps it.
pub(crate) fn sign_ins() -> HashMap<AgentId, SignIn> {
    HashMap::from([
        (
            AgentId::Claude,
            SignIn {
                credentials: claude::probe::credentials_path(),
                vendor_store: Some(|_| claude::probe::keychain_sign_in()),
                vendor_version: Some(claude::probe::keychain_version),
            },
        ),
        (
            AgentId::Codex,
            SignIn {
                credentials: codex::credentials_path(),
                vendor_store: Some(codex::sign_in),
                vendor_version: None,
            },
        ),
    ])
}
