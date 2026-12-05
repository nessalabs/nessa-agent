use std::fmt;

use async_trait::async_trait;
use nessa_deployment::DeploymentId;

use crate::domain::{InstanceKey, ProviderInstanceId, SandboxId, SandboxSpec, SnapshotRef};

#[async_trait]
pub trait SandboxProvider: Send + Sync + 'static {
    fn capabilities(&self) -> ProviderCapabilities;
    async fn create(&self, key: &InstanceKey, spec: &SandboxSpec) -> Result<Created, SandboxError>;
    async fn restore(
        &self,
        key: &InstanceKey,
        spec: &SandboxSpec,
        from: &SnapshotRef,
    ) -> Result<Created, SandboxError>;
    async fn start(&self, key: &InstanceKey) -> Result<Asked, SandboxError>;
    async fn stop(&self, key: &InstanceKey) -> Result<Asked, SandboxError>;
    async fn state(&self, key: &InstanceKey) -> Result<InstanceState, SandboxError>;
    async fn snapshot(
        &self,
        key: &InstanceKey,
        request: SnapshotRequest,
    ) -> Result<SnapshotRef, SandboxError>;
    async fn delete_snapshot(&self, snapshot: &SnapshotRef) -> Result<Asked, SandboxError>;
    async fn destroy(&self, key: &InstanceKey) -> Result<Destroyed, SandboxError>;
    async fn list(&self, sandbox: &SandboxId) -> Result<Vec<Listed>, SandboxError>;
    async fn list_deployment(&self, deployment: &DeploymentId)
        -> Result<Vec<Listed>, SandboxError>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProviderCapabilities {
    pub kind: ProviderKind,
    pub snapshots: SnapshotMode,
    pub egress: EgressEnforcement,
    pub idempotency: Idempotency,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ProviderKind {
    Memory,
    LocalProcess,
    Cloudflare,
    FlyMachines,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SnapshotMode {
    Native { max_bytes: u64 },
    RunnerArchive { max_bytes: u64 },
}

impl SnapshotMode {
    pub fn max_bytes(self) -> u64 {
        match self {
            Self::Native { max_bytes } | Self::RunnerArchive { max_bytes } => max_bytes,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EgressEnforcement {
    Outside,
    InsideOnly,
    None,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Idempotency {
    Native,
    Tagged,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Created {
    pub instance: ProviderInstanceId,
    pub state: InstanceState,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Asked {
    Asked,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum InstanceState {
    Absent,
    Starting,
    Running,
    Stopping,
    Stopped,
    Gone,
}

impl InstanceState {
    pub fn at_rest(self) -> bool {
        matches!(self, Self::Absent | Self::Stopped | Self::Gone)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Destroyed {
    Confirmed,
    Uncertain,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Listed {
    pub key: InstanceKey,
    pub instance: ProviderInstanceId,
    pub state: InstanceState,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SnapshotRequest {
    pub upload: Option<PresignedUpload>,
}

#[derive(Clone, Eq, PartialEq)]
pub struct PresignedUpload {
    pub id: String,
    pub url: String,
    pub expires_at_ms: u64,
    pub max_bytes: u64,
}

impl fmt::Debug for PresignedUpload {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PresignedUpload")
            .field("id", &self.id)
            .field("url", &"<signed>")
            .field("expires_at_ms", &self.expires_at_ms)
            .field("max_bytes", &self.max_bytes)
            .finish()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SandboxError {
    Unavailable(String),
    Uncertain(String),
    Refused(SandboxRefusal),
    NotFound,
    SnapshotTooLarge { max_bytes: u64 },
    InvalidSpec(String),
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum SandboxRefusal {
    Quota,
    ImageNotAdmitted,
    SizeNotOffered,
    KeyRetired,
    EgressUnenforceable,
}

impl fmt::Display for SandboxError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable(detail) => {
                write!(formatter, "sandbox provider unavailable: {detail}")
            }
            Self::Uncertain(detail) => write!(formatter, "sandbox provider answer lost: {detail}"),
            Self::Refused(refusal) => write!(formatter, "sandbox provider refused: {refusal:?}"),
            Self::NotFound => formatter.write_str("no such sandbox instance or snapshot"),
            Self::SnapshotTooLarge { max_bytes } => {
                write!(formatter, "snapshot is over {max_bytes} bytes")
            }
            Self::InvalidSpec(detail) => write!(formatter, "invalid sandbox spec: {detail}"),
        }
    }
}

impl std::error::Error for SandboxError {}
