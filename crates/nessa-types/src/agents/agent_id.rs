use super::{vendors, AgentDescriptor};

/// A coding agent Nessa knows by name.
///
/// Only agents Nessa has an adapter for are listed. An agent absent from here
/// is not one the server has an opinion about — it is one Nessa cannot drive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum AgentId {
    /// The agent its descriptor in `vendors` describes.
    Claude,
    /// The agent its descriptor in `vendors` describes.
    Codex,
    /// The agent its descriptor in `vendors` describes.
    Opencode,
    /// The agent its descriptor in `vendors` describes.
    Kiro,
}

impl AgentId {
    /// Every agent the server will report on, in listing order.
    pub const ALL: &'static [AgentId] = &[
        AgentId::Claude,
        AgentId::Codex,
        AgentId::Opencode,
        AgentId::Kiro,
    ];

    /// The one name this agent is known by outside the server.
    ///
    /// Configuration, the readiness route, the socket, and the conversation
    /// records on disk all name agents, and they must all name them the same
    /// way: a conversation stored as `codex` has to be the agent setup offered
    /// and the launcher starts. That makes the name part of the identity rather
    /// than a per-boundary spelling, which is why it lives here. Changing one is
    /// a change to every boundary at once, including records already written.
    pub fn name(self) -> &'static str {
        self.descriptor().name
    }

    /// Everything Nessa knows about this agent.
    pub fn descriptor(self) -> &'static AgentDescriptor {
        match self {
            AgentId::Claude => &vendors::claude::DESCRIPTOR,
            AgentId::Codex => &vendors::codex::DESCRIPTOR,
            AgentId::Opencode => &vendors::opencode::DESCRIPTOR,
            AgentId::Kiro => &vendors::kiro::DESCRIPTOR,
        }
    }

    /// Whether being signed in somewhere is a precondition for running this
    /// agent at all.
    ///
    /// Every configured agent uses a person's vendor account. Packaged OpenCode
    /// starts on a metered Zen model, so a supported saved API key is a launch
    /// precondition rather than an optional upgrade from a free default.
    pub fn needs_sign_in(self) -> bool {
        self.descriptor().needs_sign_in
    }

    /// The agent that name belongs to, or nothing for a name this server has no
    /// adapter for. Unknown is never resolved to a default: a configuration or a
    /// stored record naming an agent Nessa cannot drive is a fact to report, not
    /// one to quietly substitute another agent for.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|agent| agent.name() == name)
    }

    /// The name this agent's provider binding gives the sessions it opens,
    /// which a conversation's history records as its provider identity. Each
    /// binding owns its name; this only says which binding is whose.
    pub fn provider_name(self) -> &'static str {
        self.descriptor().provider_name
    }

    /// The agent whose binding opens sessions under `provider`, as a history
    /// records it, or nothing for one Nessa has no agent for.
    pub fn of_provider(provider: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|agent| agent.provider_name() == provider)
    }
}

#[cfg(test)]
#[path = "../../tests/agents/agent_id.rs"]
mod tests;
