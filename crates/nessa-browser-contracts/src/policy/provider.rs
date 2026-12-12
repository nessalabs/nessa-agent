//! The policy snapshot and the read trait.

use std::fmt;

use crate::caps::MAX_ORG_LABEL_CHARS;
use crate::identity::PolicyRevision;
use crate::page::ConcreteHost;

/// How far an agent may drive the in-app browser.
///
/// The spellings are the ones a policy document uses for the same three modes.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum AgentAccessMode {
    /// The agent does not drive the browser.
    Off,
    /// The agent reaches the browser only through the local gateway.
    LocalGatewayOnly,
    /// The agent may drive the browser.
    On,
}

impl AgentAccessMode {
    /// The document spelling of this mode.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::LocalGatewayOnly => "local_gateway_only",
            Self::On => "on",
        }
    }
}

impl fmt::Display for AgentAccessMode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// Why an organization label was rejected.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LabelError {
    /// The label is empty, too long, has surrounding whitespace, or a control character.
    Label,
}

impl fmt::Display for LabelError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("organization label")
    }
}

impl std::error::Error for LabelError {}

/// The organization name shown on a managed-by row.
///
/// The policy document decides which names may be published. This label is
/// the text the provider already chose, and it cannot be blank.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct OrgLabel(String);

impl OrgLabel {
    /// A label of at most [`MAX_ORG_LABEL_CHARS`] characters.
    pub fn parse(text: &str) -> Result<Self, LabelError> {
        let count = text.chars().count();
        if count == 0 || count > MAX_ORG_LABEL_CHARS {
            return Err(LabelError::Label);
        }
        let edges = text.chars().next().is_some_and(char::is_whitespace)
            || text.chars().next_back().is_some_and(char::is_whitespace);
        if edges || text.chars().any(char::is_control) {
            return Err(LabelError::Label);
        }
        Ok(Self(text.to_string()))
    }

    /// The label as stored.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Who published the policy the snapshot came from.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub enum ManagedBy {
    /// The person's own policy.
    Local,
    /// A policy published for this organization.
    Organization(OrgLabel),
}

/// The policy facts a phase can read without the policy document.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PolicySnapshot {
    revision: PolicyRevision,
    access: AgentAccessMode,
    proxy_configured: bool,
    extra_ca_configured: bool,
    managed_by: ManagedBy,
}

impl PolicySnapshot {
    /// A snapshot of facts the provider is publishing.
    pub fn new(
        revision: PolicyRevision,
        access: AgentAccessMode,
        proxy_configured: bool,
        extra_ca_configured: bool,
        managed_by: ManagedBy,
    ) -> Self {
        Self {
            revision,
            access,
            proxy_configured,
            extra_ca_configured,
            managed_by,
        }
    }

    /// The revision the snapshot names.
    pub fn revision(&self) -> PolicyRevision {
        self.revision
    }

    /// How far an agent may drive the browser.
    pub fn access(&self) -> AgentAccessMode {
        self.access
    }

    /// Whether a proxy is configured. The endpoint stays with the policy document.
    pub fn proxy_configured(&self) -> bool {
        self.proxy_configured
    }

    /// Whether an extra CA is configured. The certificates stay with the policy document.
    pub fn extra_ca_configured(&self) -> bool {
        self.extra_ca_configured
    }

    /// Who published the policy.
    pub fn managed_by(&self) -> &ManagedBy {
        &self.managed_by
    }
}

/// The read and the allowlist hook.
///
/// `generation` changes when the published snapshot changes. Callers keep the
/// last generation they saw.
pub trait BrowserPolicyProvider: Send {
    /// The snapshot the provider is publishing.
    fn snapshot(&self) -> PolicySnapshot;

    /// A counter that moves on each publish.
    fn generation(&self) -> u64;

    /// Whether `host` is allowed. The provider owns the answer.
    fn allows(&self, host: &ConcreteHost) -> bool;
}
