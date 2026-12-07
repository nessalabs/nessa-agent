use nessa_types::agents::AgentId;

use crate::spec::{AgentLaunchSpec, EgressProvider};

pub(crate) mod claude;
pub(crate) mod codex;

pub(crate) struct SandboxKind {
    pub(crate) agent: AgentId,
    pub(crate) provider: EgressProvider,
    pub(crate) spec: fn() -> AgentLaunchSpec,
}

pub(crate) const SANDBOX_KINDS: &[SandboxKind] = &[claude::KIND, codex::KIND];

pub(crate) fn sandbox_kind(agent: AgentId) -> Option<&'static SandboxKind> {
    SANDBOX_KINDS.iter().find(|kind| kind.agent == agent)
}
