//! What Nessa knows about each coding agent it can run, as plain data.
//!
//! ```text
//! vendors/<agent>.rs ──DESCRIPTOR──▶ vendors/mod.rs LIST ──▶ AgentId, composition, the wire
//! ```
//!
//! Shared code reads an agent's facts from its descriptor and never names
//! the agent; a new agent is one more module under `vendors/` and one more
//! entry in the list (design/features/agents/agent-descriptors.md).

/// The descriptor of every agent Nessa can run, one module each.
pub mod vendors;

/// One agent's facts, every one stated: a descriptor is built field by
/// field, never from another descriptor or a default.
#[derive(Debug, PartialEq, Eq)]
pub struct AgentDescriptor {
    /// The one name the agent is known by outside the server: configuration,
    /// the wire and stored conversation records.
    pub name: &'static str,
    /// The name a person reads.
    pub display_name: &'static str,
    /// The provider name its binding records in a session's history.
    pub provider_name: &'static str,
    /// Whether being signed in somewhere is a precondition for running it.
    pub needs_sign_in: bool,
    /// The kinds of account it can run under, the first being the default.
    pub account_kinds: &'static [AccountKind],
    /// The command of its mock agent, when one exists.
    pub mock_command: Option<&'static str>,
}

/// What an agent account is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AccountKind {
    /// The sign-in the agent finds on its own on this machine.
    Default,
    /// A sign-in kept in a folder of its own on this machine.
    Folder,
    /// An API key Nessa keeps.
    ApiKey,
}

/// Every agent, in listing order.
pub fn all() -> &'static [&'static AgentDescriptor] {
    vendors::LIST
}

/// The agent known by `name`, or nothing for a name no descriptor has.
pub fn named(name: &str) -> Option<&'static AgentDescriptor> {
    vendors::LIST
        .iter()
        .copied()
        .find(|agent| agent.name == name)
}

/// The agent whose binding records `provider`, or nothing.
pub fn of_provider(provider: &str) -> Option<&'static AgentDescriptor> {
    vendors::LIST
        .iter()
        .copied()
        .find(|agent| agent.provider_name == provider)
}

#[cfg(test)]
#[path = "../../tests/agents/descriptors.rs"]
mod tests;
