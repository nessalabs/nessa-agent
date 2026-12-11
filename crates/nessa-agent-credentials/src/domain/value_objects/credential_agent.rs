use std::{error::Error, fmt};

use nessa_types::agents::{
    vendors, AgentCredentialKind, AgentDescriptor, AgentId, AgentRegistry, Credential,
};

/// A local agent for which Nessa explicitly stores a credential: one whose
/// descriptor says Nessa keeps it. An agent that keeps its own sign-in has
/// none, so it cannot acquire a Nessa keychain account through this type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CredentialAgent(AgentId);

impl CredentialAgent {
    /// The agent, when Nessa keeps its credential.
    pub fn of(agent: AgentId) -> Option<Self> {
        matches!(
            vendors::compiled(agent)?.credential,
            Credential::Kept { .. }
        )
        .then_some(Self(agent))
    }

    /// The agent whose name this is, when Nessa keeps its credential.
    pub fn named(name: &str) -> Option<Self> {
        AgentId::parse(name).and_then(Self::of)
    }

    /// Every agent whose credential Nessa keeps, in listing order.
    pub fn all() -> impl Iterator<Item = Self> {
        AgentRegistry::compiled()
            .ids()
            .filter_map(Self::of)
            .collect::<Vec<_>>()
            .into_iter()
    }

    /// The agent.
    pub fn agent(self) -> AgentId {
        self.0
    }

    /// The canonical protocol name used by infrastructure mappings.
    pub fn as_str(self) -> &'static str {
        self.descriptor().name
    }

    /// The variables of the gateway's own environment that hold it standalone.
    pub fn environment(self) -> &'static [(&'static str, AgentCredentialKind)] {
        self.descriptor().kept_environment()
    }

    fn descriptor(self) -> &'static AgentDescriptor {
        vendors::compiled(self.0).expect("a credential agent is compiled into this build")
    }
}

/// The durable stage and optional instance that scope Nessa-owned credentials.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CredentialNamespace {
    stage: String,
    instance: Option<String>,
}

impl CredentialNamespace {
    /// Build a namespace whose values are each one safe account component.
    ///
    /// # Errors
    /// Returns [`CredentialNamespaceError`] when either supplied value is
    /// empty or contains anything except ASCII letters, digits, `-`, and `_`.
    pub fn new(stage: String, instance: Option<String>) -> Result<Self, CredentialNamespaceError> {
        if !segment(&stage) || instance.as_deref().is_some_and(|value| !segment(value)) {
            return Err(CredentialNamespaceError);
        }
        Ok(Self { stage, instance })
    }

    /// The packaged service stage.
    pub fn stage(&self) -> &str {
        &self.stage
    }

    /// The explicit service instance, when this is not the default instance.
    pub fn instance(&self) -> Option<&str> {
        self.instance.as_deref()
    }

    /// Scope one canonical keychain item to this stage and instance.
    ///
    /// # Errors
    /// Returns [`CredentialNamespaceError`] when `item` is not one safe
    /// account component. Infrastructure parses this from the bundled mapping
    /// before calling this method.
    pub fn account(&self, item: &str) -> Result<String, CredentialNamespaceError> {
        if !segment(item) {
            return Err(CredentialNamespaceError);
        }
        Ok(match &self.instance {
            Some(instance) => format!("{}:{instance}:{item}", self.stage),
            None => format!("{}:{item}", self.stage),
        })
    }
}

fn segment(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

/// A credential namespace or mapped item is not one safe account component.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CredentialNamespaceError;

impl fmt::Display for CredentialNamespaceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("credential namespace must contain safe nonempty components")
    }
}

impl Error for CredentialNamespaceError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_names_are_scoped_once_by_stage_and_instance() {
        let namespace = CredentialNamespace::new("ci".into(), Some("one".into())).unwrap();
        assert_eq!(
            namespace.account("claude-api-key").unwrap(),
            "ci:one:claude-api-key"
        );
        assert_eq!(namespace.stage(), "ci");
        assert_eq!(namespace.instance(), Some("one"));
    }

    #[test]
    fn unsafe_namespace_and_item_components_are_refused() {
        assert_eq!(
            CredentialNamespace::new("../prod".into(), None),
            Err(CredentialNamespaceError)
        );
        assert_eq!(
            CredentialNamespace::new("prod".into(), Some("".into())),
            Err(CredentialNamespaceError)
        );
        let namespace = CredentialNamespace::new("prod".into(), None).unwrap();
        assert_eq!(namespace.account("../key"), Err(CredentialNamespaceError));
    }
}
