use super::{vendors, AgentDescriptor};

/// A coding agent Nessa knows by name: a handle into the descriptor list.
///
/// Only agents Nessa has an adapter for are listed. An agent absent from here
/// is not one the server has an opinion about — it is one Nessa cannot drive.
/// There are no variants, so shared code cannot branch on which agent it
/// runs; it reads the descriptor. Each agent's handle is a constant in its own
/// module under `vendors/`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct AgentId(&'static AgentDescriptor);

impl AgentId {
    /// Every agent the server will report on, in listing order.
    pub const ALL: &'static [AgentId] = vendors::IDS;

    /// The handle of the agent `descriptor` describes.
    pub(super) const fn of(descriptor: &'static AgentDescriptor) -> Self {
        Self(descriptor)
    }

    /// The one name this agent is known by outside the server.
    ///
    /// Configuration, the readiness route, the socket, and the conversation
    /// records on disk all name agents, and they must all name them the same
    /// way: a conversation stored as one name has to be the agent setup offered
    /// and the launcher starts. That makes the name part of the identity rather
    /// than a per-boundary spelling. Changing one is a change to every boundary
    /// at once, including records already written.
    pub fn name(self) -> &'static str {
        self.0.name
    }

    /// Everything Nessa knows about this agent.
    pub fn descriptor(self) -> &'static AgentDescriptor {
        self.0
    }

    /// Whether being signed in somewhere is a precondition for running this
    /// agent at all.
    pub fn needs_sign_in(self) -> bool {
        self.0.needs_sign_in
    }

    /// The agent that name belongs to, or nothing for a name this server has no
    /// adapter for. Unknown is never resolved to a default: a configuration or a
    /// stored record naming an agent Nessa cannot drive is a fact to report, not
    /// one to quietly substitute another agent for.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|agent| agent.name() == name)
    }

    /// The name this agent's provider binding gives the sessions it opens,
    /// which a conversation's history records as its provider identity.
    pub fn provider_name(self) -> &'static str {
        self.0.provider_name
    }

    /// The agent whose binding opens sessions under `provider`, as a history
    /// records it, or nothing for one Nessa has no agent for.
    pub fn of_provider(provider: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|agent| agent.provider_name() == provider)
    }

    fn position(self) -> usize {
        Self::ALL
            .iter()
            .position(|agent| agent.name() == self.name())
            .unwrap_or(usize::MAX)
    }
}

impl std::hash::Hash for AgentId {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.name().hash(state);
    }
}

impl PartialOrd for AgentId {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for AgentId {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.position().cmp(&other.position())
    }
}

impl std::fmt::Debug for AgentId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.name())
    }
}

#[cfg(test)]
#[path = "../../tests/agents/agent_id.rs"]
mod tests;
