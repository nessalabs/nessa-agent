//! What one launch of an agent is: which agent, under which account, with
//! which model, from which program.
//!
//! ```text
//! LaunchIdentity { agent, account, model } + LaunchSource ──▶ one provider builder
//! OpeningGate(identity, purpose) ──▶ admitted | refused, before any process starts
//! ```
//!
//! The provider builder is the only reader of these values; the accounts
//! work fills `account` and the gate, which in this refactor are the default
//! account and a gate that admits everything.

use super::AgentId;

/// Which account a launch runs under.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum AccountRef {
    /// The sign-in the agent finds on its own on this machine.
    Default,
    /// A registered account, by the id its registry gives it.
    Registered(String),
}

/// One launch's identity: the agent, the account and the model it runs.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct LaunchIdentity {
    /// The agent.
    pub agent: AgentId,
    /// The account it runs under.
    pub account: AccountRef,
    /// The catalog model id, or none for the agent's own default.
    pub model: Option<String>,
}

impl LaunchIdentity {
    /// `agent` under its default account and default model.
    pub fn default_of(agent: AgentId) -> Self {
        Self {
            agent,
            account: AccountRef::Default,
            model: None,
        }
    }
}

/// Which program a launch starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LaunchSource {
    /// The adapter shipped inside Nessa.
    Bundled,
    /// The adapter the person installed on this machine.
    Installed,
    /// An adapter Nessa downloaded and keeps up to date.
    Managed,
    /// The agent's mock, the descriptor's `mock_command`: no account and no
    /// credential, for tests and demos.
    Mock,
}

/// Why a process of an agent is about to start.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OpeningPurpose {
    /// A conversation turn, first or resumed.
    Turn,
    /// Warming a process up before the first turn.
    WarmUp,
    /// Asking the agent whether it is signed in, or its limits.
    StatusProbe,
    /// Deleting the agent's own record of a session.
    Delete,
}

/// Why an opening was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpeningRefusal {
    /// The stable code the wire reports.
    pub code: &'static str,
}

/// Decides, before any process starts, whether a launch may open.
pub trait OpeningGate: Send + Sync {
    /// Admit or refuse `identity` opening for `purpose`.
    fn admit(
        &self,
        identity: &LaunchIdentity,
        purpose: OpeningPurpose,
    ) -> Result<(), OpeningRefusal>;
}

/// The gate of this refactor: it admits every opening.
#[derive(Clone, Copy, Debug, Default)]
pub struct AdmitAll;

impl OpeningGate for AdmitAll {
    fn admit(&self, _: &LaunchIdentity, _: OpeningPurpose) -> Result<(), OpeningRefusal> {
        Ok(())
    }
}
