use std::fmt;

use nessa_deployment_core::{Epoch, Revision};

use super::{EgressCandidate, EgressVerdict, SandboxRecord};
use crate::domain::{InstanceKey, SandboxId, SnapshotRef};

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
    RunnerGivenUp,
    SweepOrphan,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EffectKind {
    DestroyInstance,
    DeleteSnapshot(SnapshotRef),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EffectOutcome {
    Asked,
    Confirmed,
    NotFound,
    Uncertain,
    Failed(String),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SandboxEffect {
    pub kind: EffectKind,
    pub outcome: EffectOutcome,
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
    pub effect: Option<SandboxEffect>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SandboxAuditError(pub String);

impl fmt::Display for SandboxAuditError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "sandbox audit not recorded: {}", self.0)
    }
}

impl std::error::Error for SandboxAuditError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EgressDecisionEvent {
    pub conversation: String,
    pub candidate: EgressCandidate,
    pub verdict: EgressVerdict,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EgressConnectionEvent {
    pub conversation: String,
    pub run: String,
    pub report: nessa_protocol::sandbox_runner::EgressConnection,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum UploadEnd {
    Abandoned { instance: InstanceKey, why: String },
    Unnamed,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UploadEndedEvent {
    pub upload: String,
    pub end: UploadEnd,
    pub initiator: Initiator,
    pub epoch: Epoch,
    pub outcome: EffectOutcome,
}

pub trait SandboxAudit: Send + Sync + 'static {
    fn record(&self, event: SandboxAuditEvent) -> Result<(), SandboxAuditError>;
    fn upload_ended(&self, event: UploadEndedEvent) -> Result<(), SandboxAuditError>;
    fn egress(&self, event: EgressDecisionEvent) -> Result<(), SandboxAuditError>;
    fn connection(&self, event: EgressConnectionEvent) -> Result<(), SandboxAuditError>;
}
