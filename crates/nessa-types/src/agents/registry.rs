use super::{vendors, AgentDescriptor, AgentId};

/// What kind of agent a registry entry is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentKind {
    /// An agent whose driver is compiled into this build.
    Compiled,
    /// A plain ACP agent the catalog lists.
    StandardAcp,
}

impl AgentKind {
    /// The kind's name on the wire.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Compiled => "compiled",
            Self::StandardAcp => "standard-acp",
        }
    }
}

/// One agent a registry lists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegistryEntry {
    id: AgentId,
    descriptor: &'static AgentDescriptor,
}

impl RegistryEntry {
    /// The agent's name.
    pub fn id(&self) -> AgentId {
        self.id
    }

    /// The agent's facts.
    pub fn descriptor(&self) -> &'static AgentDescriptor {
        self.descriptor
    }

    /// What kind of agent it is.
    pub fn kind(&self) -> AgentKind {
        AgentKind::Compiled
    }
}

/// Why a registry could not be built.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegistryError {
    /// More agents than [`AgentRegistry::MAX_AGENTS`].
    TooMany,
    /// Two entries share a name.
    Duplicate(AgentId),
    /// An entry names an agent this build has no driver for.
    Unknown(AgentId),
}

impl std::fmt::Display for RegistryError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooMany => write!(
                formatter,
                "the registry lists more than {} agents",
                AgentRegistry::MAX_AGENTS
            ),
            Self::Duplicate(agent) => write!(formatter, "the registry lists {agent} twice"),
            Self::Unknown(agent) => write!(formatter, "no driver runs agent {agent}"),
        }
    }
}

impl std::error::Error for RegistryError {}

/// The agents one catalog snapshot lists, in listing order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentRegistry {
    entries: Vec<RegistryEntry>,
}

impl AgentRegistry {
    /// The most agents a registry, and every wire list of agents, holds.
    pub const MAX_AGENTS: usize = 64;

    /// Every agent compiled into this build, in listing order.
    pub fn compiled() -> Self {
        Self {
            entries: vendors::LIST
                .iter()
                .map(|descriptor| RegistryEntry {
                    id: AgentId::of(descriptor),
                    descriptor,
                })
                .collect(),
        }
    }

    /// The compiled agents `agents` names, in listing order.
    pub fn of_compiled(agents: &[AgentId]) -> Result<Self, RegistryError> {
        if agents.len() > Self::MAX_AGENTS {
            return Err(RegistryError::TooMany);
        }
        let compiled = Self::compiled();
        for (at, agent) in agents.iter().enumerate() {
            if agents[..at].contains(agent) {
                return Err(RegistryError::Duplicate(*agent));
            }
            if compiled.get(*agent).is_none() {
                return Err(RegistryError::Unknown(*agent));
            }
        }
        Ok(Self {
            entries: compiled
                .entries
                .into_iter()
                .filter(|entry| agents.contains(&entry.id))
                .collect(),
        })
    }

    /// The entry of `agent`, while this registry lists it.
    pub fn get(&self, agent: AgentId) -> Option<&RegistryEntry> {
        self.entries.iter().find(|entry| entry.id == agent)
    }

    /// Every entry, in listing order.
    pub fn listed(&self) -> impl Iterator<Item = &RegistryEntry> {
        self.entries.iter()
    }

    /// Every listed agent's name, in listing order.
    pub fn ids(&self) -> impl Iterator<Item = AgentId> + '_ {
        self.entries.iter().map(RegistryEntry::id)
    }

    /// The listed agent whose models the catalog lists under `provider`.
    pub fn of_catalog_provider(&self, provider: &str) -> Option<&RegistryEntry> {
        self.entries.iter().find(|entry| {
            entry.descriptor.catalog_provider == provider
                || vendors::named_back(entry.descriptor.catalog_provider) == provider
        })
    }

    /// The listed agent the catalog files name `name`.
    pub fn of_catalog_name(&self, name: &str) -> Option<&RegistryEntry> {
        self.entries
            .iter()
            .find(|entry| entry.id.name() == name || vendors::named_back(entry.id.name()) == name)
    }

    /// The listed agent whose sessions a history records under `provider`.
    pub fn of_session_provider(&self, provider: &str) -> Option<&RegistryEntry> {
        self.entries
            .iter()
            .find(|entry| entry.descriptor.provider_name == provider)
    }
}

/// Which agents the current catalog snapshot lists.
pub trait ListedAgents: Send + Sync {
    /// The registry of the snapshot current now.
    fn listed(&self) -> std::sync::Arc<AgentRegistry>;
}

impl ListedAgents for AgentRegistry {
    fn listed(&self) -> std::sync::Arc<AgentRegistry> {
        std::sync::Arc::new(self.clone())
    }
}

#[cfg(test)]
#[path = "../../tests/agents/registry.rs"]
mod tests;
