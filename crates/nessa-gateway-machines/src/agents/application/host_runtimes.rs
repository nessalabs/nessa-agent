use super::host_environment::{Capture, CapturedEnvironment};
use super::reported_version::VerifiedVersion;
pub use crate::agents::domain::runtime_resolution::FileIdentity;
use nessa_catalog::application::CatalogAdmission;
use nessa_types::agents::runtimes::{
    AgentRuntimeStatus, InvalidReason, RuntimeRefusal, UpdateTrouble,
};
use nessa_types::agents::AgentId;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::watch;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuntimeCommandRefusal {
    Managed,
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CandidateRefusal {
    Invalid(InvalidReason),
    Managed,
    Unavailable,
}

#[derive(Clone, Debug)]
pub struct AdmittedRuntime {
    pub program: PathBuf,
    pub executable: PathBuf,
    pub identity: FileIdentity,
    pub version: VerifiedVersion,
    pub environment: Arc<CapturedEnvironment>,
    pub generation: u64,
}

#[derive(Clone, Debug)]
pub struct RuntimeUpdate {
    pub agent: AgentId,
    pub generation: u64,
    pub program: PathBuf,
    pub version: String,
    pub arguments: Vec<String>,
    pub search_path: Vec<PathBuf>,
    pub capture: Capture,
}

#[derive(Clone, Debug)]
pub enum UpdateStart {
    Started(RuntimeUpdate),
    Running(u64),
    Nothing,
}

pub trait HostRuntimes: Send + Sync {
    fn status(&self, agent: AgentId) -> AgentRuntimeStatus;
    fn statuses(&self) -> Vec<AgentRuntimeStatus>;
    fn changes(&self) -> watch::Receiver<()>;
    fn recheck(&self, agent: Option<AgentId>)
        -> Result<Vec<(AgentId, u64)>, RuntimeCommandRefusal>;
    fn validate_candidate(&self, agent: AgentId, path: &Path) -> Result<(), CandidateRefusal>;
    fn after_pin_change(&self, agent: AgentId) -> u64;
    fn admit(
        &self,
        agent: AgentId,
        admission: &CatalogAdmission,
    ) -> Result<AdmittedRuntime, RuntimeRefusal>;
    fn begin_update(&self, _agent: AgentId) -> UpdateStart {
        UpdateStart::Nothing
    }
    fn still_wanted(&self, _update: &RuntimeUpdate) -> bool {
        false
    }
    fn updater_ended(&self, _agent: AgentId) {}
    fn finish_update(&self, _agent: AgentId, _trouble: Option<UpdateTrouble>) {}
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
        nessa_types::agents::vendors::ids()
            .map(|agent| self.status(agent))
            .collect()
    }

    fn changes(&self) -> watch::Receiver<()> {
        self.changes.subscribe()
    }

    fn recheck(&self, _: Option<AgentId>) -> Result<Vec<(AgentId, u64)>, RuntimeCommandRefusal> {
        Err(RuntimeCommandRefusal::Unavailable)
    }

    fn validate_candidate(&self, _: AgentId, _: &Path) -> Result<(), CandidateRefusal> {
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
