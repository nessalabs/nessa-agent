//! Where each settled turn's sign-in outcome goes, so the gateway can tell
//! setup that an agent whose credential exists was still refused.
use nessa_protocol::agents::AgentId;

/// What a settled turn said about its agent's sign-in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnSignIn {
    /// The agent ran the turn.
    Worked,
    /// The agent refused the turn because it is not signed in.
    Refused,
}

/// Receives the sign-in outcome of every settled turn.
pub trait AgentSignInReports: Send + Sync {
    /// `agent`'s turn that settled at `settled_at_ms` ended as `outcome`.
    fn turn_settled(&self, agent: AgentId, settled_at_ms: u64, outcome: TurnSignIn);
}
