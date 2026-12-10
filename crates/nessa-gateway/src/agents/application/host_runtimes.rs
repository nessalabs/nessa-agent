use super::host_environment::CapturedEnvironment;
use nessa_catalog::application::CatalogAdmission;
use nessa_types::agents::runtimes::{AgentRuntimeStatus, InvalidReason, RuntimeRefusal};
use nessa_types::agents::AgentId;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::watch;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuntimeCommandRefusal {
    RateLimited,
    Managed,
    Unavailable,
}

impl RuntimeCommandRefusal {
    pub fn code(self) -> &'static str {
        match self {
            Self::RateLimited => "rate_limited",
            Self::Managed => RuntimeRefusal::Managed.code(),
            Self::Unavailable => "temporarily_unavailable",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CandidateRefusal {
    Invalid(InvalidReason),
    Managed,
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FileIdentity {
    pub device: u64,
    pub inode: u64,
    pub length: u64,
    pub modified_nanoseconds: i128,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CandidateFacts {
    pub executable: PathBuf,
    pub identity: FileIdentity,
    pub version: String,
}

#[derive(Clone, Debug)]
pub struct AdmittedRuntime {
    pub executable: PathBuf,
    pub identity: FileIdentity,
    pub version: String,
    pub environment: Arc<CapturedEnvironment>,
    pub generation: u64,
}

pub trait HostRuntimes: Send + Sync {
    fn status(&self, agent: AgentId) -> AgentRuntimeStatus;
    fn statuses(&self) -> Vec<AgentRuntimeStatus>;
    fn changes(&self) -> watch::Receiver<()>;
    fn recheck(&self, agent: Option<AgentId>)
        -> Result<Vec<(AgentId, u64)>, RuntimeCommandRefusal>;
    fn validate_candidate(
        &self,
        agent: AgentId,
        path: &Path,
    ) -> Result<CandidateFacts, CandidateRefusal>;
    fn after_pin_change(&self, agent: AgentId) -> u64;
    fn admit(
        &self,
        agent: AgentId,
        admission: &CatalogAdmission,
    ) -> Result<AdmittedRuntime, RuntimeRefusal>;
}

pub struct UnresolvedHostRuntimes {
    changes: watch::Sender<()>,
}

impl Default for UnresolvedHostRuntimes {
    fn default() -> Self {
        Self {
            changes: watch::channel(()).0,
        }
    }
}

impl HostRuntimes for UnresolvedHostRuntimes {
    fn status(&self, agent: AgentId) -> AgentRuntimeStatus {
        AgentRuntimeStatus::resolving(agent, 0)
    }

    fn statuses(&self) -> Vec<AgentRuntimeStatus> {
        AgentId::ALL
            .iter()
            .map(|agent| self.status(*agent))
            .collect()
    }

    fn changes(&self) -> watch::Receiver<()> {
        self.changes.subscribe()
    }

    fn recheck(&self, _: Option<AgentId>) -> Result<Vec<(AgentId, u64)>, RuntimeCommandRefusal> {
        Err(RuntimeCommandRefusal::Unavailable)
    }

    fn validate_candidate(&self, _: AgentId, _: &Path) -> Result<CandidateFacts, CandidateRefusal> {
        Err(CandidateRefusal::Unavailable)
    }

    fn after_pin_change(&self, _: AgentId) -> u64 {
        0
    }

    fn admit(
        &self,
        agent: AgentId,
        _: &CatalogAdmission,
    ) -> Result<AdmittedRuntime, RuntimeRefusal> {
        Err(self
            .status(agent)
            .admits()
            .err()
            .unwrap_or(RuntimeRefusal::Resolving))
    }
}

#[derive(Clone)]
pub struct SharedHostRuntimes(pub Arc<dyn HostRuntimes>);

impl Default for SharedHostRuntimes {
    fn default() -> Self {
        Self(Arc::new(UnresolvedHostRuntimes::default()))
    }
}
