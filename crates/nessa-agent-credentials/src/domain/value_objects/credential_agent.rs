use std::{error::Error, fmt};

use nessa_types::agents::{vendors, AgentCredentialKind, AgentDescriptor, AgentId, Credential};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CredentialAgent(AgentId);

impl CredentialAgent {
    pub fn of(agent: AgentId) -> Option<Self> {
        matches!(
            vendors::compiled(agent)?.credential,
            Credential::Kept { .. }
        )
        .then_some(Self(agent))
    }

    pub fn named(name: &str) -> Option<Self> {
        AgentId::parse(name).and_then(Self::of)
    }

    pub fn all() -> impl Iterator<Item = Self> {
        nessa_types::agents::vendors::ids()
            .filter_map(Self::of)
            .collect::<Vec<_>>()
            .into_iter()
    }

    pub fn agent(self) -> AgentId {
        self.0
    }

    pub fn as_str(self) -> &'static str {
        self.descriptor().name
    }

    pub fn environment(self) -> &'static [(&'static str, AgentCredentialKind)] {
        self.descriptor().kept_environment()
    }

    fn descriptor(self) -> &'static AgentDescriptor {
        vendors::compiled(self.0).expect("a credential agent is compiled into this build")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CredentialNamespace {
    stage: String,
    instance: Option<String>,
}

impl CredentialNamespace {
    pub fn new(stage: String, instance: Option<String>) -> Result<Self, CredentialNamespaceError> {
        if !segment(&stage) || instance.as_deref().is_some_and(|value| !segment(value)) {
            return Err(CredentialNamespaceError);
        }
        Ok(Self { stage, instance })
    }

    pub fn stage(&self) -> &str {
        &self.stage
    }

    pub fn instance(&self) -> Option<&str> {
        self.instance.as_deref()
    }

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
