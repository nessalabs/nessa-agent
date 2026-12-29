//! What Nessa knows about each coding agent it can run, as plain data.
//!
//! ```text
//! vendors/<agent>.rs ──DESCRIPTOR──▶ vendors/mod.rs LIST ──▶ AgentRegistry::compiled
//! catalog snapshot ──holds──▶ AgentRegistry ──get(AgentId)──▶ RegistryEntry ──▶ composition, the wire
//! ```
//!
//! Shared code reads an agent's facts from its descriptor and never names
//! the agent; a new agent is one more module under `vendors/` and one more
//! entry in the list (design/features/agents/agent-descriptors.md).

/// An agent account's id, presence and the one admission rule.
pub mod accounts;
mod agent_id;
/// One launch's identity, program and opening gate.
pub mod launch;
mod registry;
pub mod runtimes;
/// What the catalog says about a `standard-acp` agent.
pub mod standard;
/// The descriptor of every agent Nessa can run, one module each.
pub mod vendors;

pub use agent_id::AgentId;
pub use registry::{AgentKind, AgentRegistry, ListedAgents, RegistryEntry, RegistryError};
pub use standard::{EnabledLaunch, StandardAcpEntry, StandardAcpFacts};

/// One agent's facts, every one stated: a descriptor is built field by
/// field, never from another descriptor or a default.
#[derive(Debug, PartialEq, Eq)]
pub struct AgentDescriptor {
    /// The one name the agent is known by outside the server: configuration,
    /// the wire and stored conversation records.
    pub name: &'static str,
    /// The name a person reads, which is also how a saved usage limit names
    /// the agent: changing it changes stored records.
    pub display_name: &'static str,
    /// The provider name its binding records in a session's history.
    pub provider_name: &'static str,
    /// Whether being signed in somewhere is a precondition for running it.
    pub needs_sign_in: bool,
    /// The kinds of account it can run under, the first being the default.
    pub account_kinds: &'static [AccountKind],
    /// The command of its mock agent, when one exists.
    pub mock_command: Option<&'static str>,
    /// Who keeps the credential it runs with.
    pub credential: Credential,
    /// Whether a person may let it run its own hooks; when not, every launch
    /// asks it to skip them.
    pub native_hooks: bool,
    /// Whether it asks before every tool call it makes, so a tool policy can
    /// judge each one; an agent that runs the tools it trusts without asking
    /// is not held to one.
    pub asks_before_every_tool: bool,
    /// Whether it asks before every command it runs, too, rather than running
    /// commands in a sandbox of its own: only then can a turn of it keep a
    /// folder grant.
    pub asks_before_every_command: bool,
    /// The command a person types in a terminal to sign the agent in.
    pub terminal_sign_in: &'static str,
    /// The model catalog provider its models are listed under.
    pub catalog_provider: &'static str,
    /// The name people know the maker of its models by.
    pub model_maker: &'static str,
    /// Whether it reports provider usage limits Nessa reads and shows.
    pub reports_usage_limits: bool,
    /// Whether first-run setup offers it.
    pub offered_at_setup: bool,
    /// How Nessa starts it on this machine.
    pub launch: launch::LaunchFacts,
    /// The id of the logo a client draws for it, a key of the client's own
    /// table of published marks.
    pub mark: &'static str,
    /// The 3D figure first-run setup stands it on, when it has one.
    pub figure: Option<&'static str>,
    /// The id of the light its sign-in card glows with.
    pub sign_in_art: &'static str,
    /// What a person is told beside the key field when it signs in with a key
    /// Nessa keeps, when there is more to say than its name.
    pub key_hint: Option<&'static str>,
    /// The names its program reports itself by inside a terminal.
    pub terminal_apps: &'static [&'static str],
    /// The catalog model a new chat's composer starts on when this agent is
    /// the first one offered, when that differs from the catalog's first.
    pub composer_default_model: Option<&'static str>,
    /// Models a new chat's composer started on before that. A saved project
    /// on one of them was never given a model of its own by a person.
    pub former_default_models: &'static [&'static str],
    /// The model Nessa suggests when a project asks this agent to do a step
    /// of its work; `None` for an agent Nessa suggests for none.
    pub usual_model: Option<UsualModel>,
}

/// The model an agent is suggested with for a step of a project's work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UsualModel {
    /// The catalog model.
    pub model: &'static str,
    /// Whether planning goes to this agent first.
    pub plans: bool,
}

/// Who keeps the credential an agent runs with.
#[derive(Debug, PartialEq, Eq)]
pub enum Credential {
    /// The agent keeps its own sign-in; Nessa stores none for it.
    Native,
    /// Nessa keeps one in the keychain; standalone, these variables of the
    /// gateway's own environment hold it, in the order they are read.
    Kept {
        /// Each variable and what its value is.
        environment: &'static [(&'static str, AgentCredentialKind)],
    },
}

/// The provider meaning of a credential's private text.
///
/// Provider adapters must preserve this distinction when selecting the child
/// process environment variable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AgentCredentialKind {
    /// A provider API key.
    ApiKey,
    /// A vendor OAuth token.
    OAuthToken,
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

impl AgentDescriptor {
    /// Whether team profiles may run it: only an agent that reaches its
    /// provider through sandbox egress can be placed in a team sandbox.
    pub fn runs_team_profiles(&self) -> bool {
        self.launch.sandbox_egress.is_some()
    }

    /// The variables Nessa hands it its kept credential in, by kind; empty
    /// when Nessa keeps none for it or hands it none through a variable.
    pub fn kept_environment(&self) -> &'static [(&'static str, AgentCredentialKind)] {
        match self.credential {
            Credential::Kept { environment } => environment,
            Credential::Native => &[],
        }
    }

    /// Every variable of the gateway's own environment a launch hands it as
    /// its sign-in.
    pub fn credential_variables(&self) -> impl Iterator<Item = &'static str> {
        self.kept_environment()
            .iter()
            .map(|(variable, _)| *variable)
            .chain(self.launch.ambient_credential.iter().copied())
    }
}

#[cfg(test)]
#[path = "../../tests/agents/descriptors.rs"]
mod tests;
