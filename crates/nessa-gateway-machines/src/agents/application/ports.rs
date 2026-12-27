use crate::agents::domain::SignInVersion;
pub use nessa_agent_credentials::{AgentCredential, AgentCredentialKind};
use nessa_types::agents::AgentId;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentCredentialFailure {
    Unavailable,
    Invalid,
}

pub trait AgentCredentialSource: Send + Sync {
    fn read(&self, agent: AgentId) -> Result<Option<AgentCredential>, AgentCredentialFailure>;
    fn launched(
        &self,
        _session: &str,
        _agent: AgentId,
        _kind: Option<AgentCredentialKind>,
    ) -> Option<LaunchLease> {
        None
    }
    fn recording(&self, source: Arc<dyn AgentCredentialSource>) -> Arc<dyn AgentCredentialSource> {
        source
    }
}

pub struct NoCredential;

impl AgentCredentialSource for NoCredential {
    fn read(&self, _agent: AgentId) -> Result<Option<AgentCredential>, AgentCredentialFailure> {
        Ok(None)
    }
}

pub struct LaunchLease {
    _retire: Box<dyn Send + Sync>,
}

impl LaunchLease {
    pub fn new(retire: impl Send + Sync + 'static) -> Self {
        Self {
            _retire: Box::new(retire),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeFailure {
    NothingToAsk,
    Unanswered,
    CleanupUnconfirmed,
    Unusable,
}

pub struct AgentProbeEvidence {
    pub installed: Result<bool, ProbeFailure>,
    pub authenticated: Option<Result<bool, ProbeFailure>>,
}

pub trait AgentProbe: Send + Sync {
    fn evidence(&self, agent: AgentId) -> Option<AgentProbeEvidence>;

    fn sign_in_version(&self, _agent: AgentId) -> Option<SignInVersion> {
        None
    }

    fn changes(&self) -> Option<tokio::sync::watch::Receiver<()>> {
        None
    }
}
