use std::fmt;

use nessa_deployment::{application::Revision, Epoch};

use super::SandboxRecord;
use crate::domain::{InstanceKey, SandboxId};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SandboxAction {
    RollForward,
    Wake,
    WakeRefusedByProvider,
    Admit,
    Sleep,
    Reset,
    Destroy,
    WakeTimedOut,
    Settled,
    RunnerLost,
    OrphanDestroyed,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Initiator {
    Person(String),
    Runner(InstanceKey),
    Leader,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SandboxAuditEvent {
    pub sandbox: SandboxId,
    pub action: SandboxAction,
    pub initiator: Initiator,
    pub epoch: Epoch,
    pub before: Option<SandboxRecord>,
    pub after: Option<SandboxRecord>,
    pub revision: Option<Revision>,
    pub instance: InstanceKey,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SandboxAuditError(pub String);

impl fmt::Display for SandboxAuditError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "sandbox audit not recorded: {}", self.0)
    }
}

impl std::error::Error for SandboxAuditError {}

pub trait SandboxAudit: Send + Sync + 'static {
    fn record(&self, event: SandboxAuditEvent) -> Result<(), SandboxAuditError>;
}
