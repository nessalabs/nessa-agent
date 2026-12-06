use super::{background_tasks::BackgroundRun, LeaseRelease};
use crate::domain::{BackgroundCommand, TaskOutcome, TaskStop};
use nessa_sdk::application::agent_execution::providers::HarnessHost;
use nessa_sdk::domain::agent_execution::leases::{
    LeaseCleanup, LeaseEndCause, LeaseId, LeaseRefusal,
};
use std::{future::Future, pin::Pin, sync::Arc};
use tokio::sync::{broadcast, watch};

pub type SandboxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SandboxPhase {
    Asleep,
    Waking,
    Awake,
    Sleeping,
    Unavailable,
}

impl SandboxPhase {
    pub fn wire(self) -> &'static str {
        match self {
            Self::Asleep => "asleep",
            Self::Waking => "waking",
            Self::Awake => "awake",
            Self::Sleeping => "sleeping",
            Self::Unavailable => "unavailable",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SandboxView {
    pub phase: SandboxPhase,
    pub generation: u64,
    pub since_ms: u64,
    pub wake_budget_ms: Option<u64>,
}

pub struct SandboxOpen<'a> {
    pub conversation: &'a str,
    pub lease: &'a LeaseId,
    pub initiator: Option<&'a str>,
    pub agent: &'a str,
}

pub trait SandboxRun: Send + Sync {
    fn host(&self) -> Arc<dyn HarnessHost>;
    fn turn_starting(&self, _execution: &str) {}
    fn ends(&self) -> SandboxFuture<'static, LeaseEndCause>;
    fn end(&self, cause: LeaseEndCause) -> SandboxFuture<'_, LeaseRelease>;
    /// Resolves once the sandbox can say what the run's cleanup took: an
    /// [`Self::end`] it left unanswered answers when asked again.
    fn accounted(&self) -> SandboxFuture<'static, ()>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SandboxResetError {
    TurnRunning,
    NotLeading,
    Unavailable,
}

pub trait OrgSandboxes: Send + Sync {
    fn open<'a>(
        &'a self,
        open: SandboxOpen<'a>,
    ) -> SandboxFuture<'a, Result<Arc<dyn SandboxRun>, LeaseRefusal>>;
    fn account<'a>(
        &'a self,
        conversation: &'a str,
        lease: &'a LeaseId,
    ) -> SandboxFuture<'a, Option<LeaseCleanup>>;
    fn view(&self, conversation: &str) -> Option<SandboxView>;
    fn reset<'a>(
        &'a self,
        conversation: &'a str,
        person: &'a str,
    ) -> SandboxFuture<'a, Result<Option<SandboxView>, SandboxResetError>>;
    fn changes(&self) -> broadcast::Receiver<String>;
    fn task(
        &self,
        conversation: String,
        command: BackgroundCommand,
        stop: watch::Receiver<Option<TaskStop>>,
    ) -> BackgroundRun<'_, TaskOutcome>;
}
