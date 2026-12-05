use std::fmt;

use nessa_deployment::{
    application::{Applied, Revision},
    Epoch, Fenced, StoreIncarnation,
};

use super::ProviderKind;
use crate::domain::{Generation, InstanceKey, InstanceNonce, SandboxId, SnapshotRef};

pub trait SandboxStore: Send + Sync + 'static {
    fn raise(&self, epoch: Epoch) -> Result<Fenced, SandboxStoreError>;
    fn load(&self, sandbox: &SandboxId) -> Result<Option<Stored>, SandboxStoreError>;
    fn list(&self) -> Result<Vec<Stored>, SandboxStoreError>;
    fn apply(
        &self,
        epoch: Epoch,
        sandbox: &SandboxId,
        expected: Option<Revision>,
        record: &SandboxRecord,
    ) -> Result<Applied, SandboxStoreError>;
    fn remove(
        &self,
        epoch: Epoch,
        sandbox: &SandboxId,
        expected: Revision,
    ) -> Result<Applied, SandboxStoreError>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Stored {
    pub revision: Revision,
    pub record: SandboxRecord,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SandboxRecord {
    pub sandbox: SandboxId,
    pub conversation: String,
    pub store: StoreIncarnation,
    pub generation: Generation,
    pub state: SandboxState,
    pub snapshot: Option<SnapshotRef>,
    pub provider: ProviderKind,
    pub spec_digest: [u8; 32],
    pub last_active_ms: u64,
}

impl SandboxRecord {
    pub fn instance_key(&self) -> InstanceKey {
        InstanceKey {
            sandbox: self.sandbox.clone(),
            store: self.store,
            generation: self.generation,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SandboxState {
    Asleep,
    Waking {
        asked_at_ms: u64,
        attempt: u32,
    },
    Awake {
        instance: InstanceNonce,
        since_ms: u64,
    },
    Stopping {
        asked_at_ms: u64,
    },
    Destroying,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SandboxStoreError {
    Unavailable(String),
    Corrupt(String),
}

impl fmt::Display for SandboxStoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable(detail) => write!(formatter, "sandbox store unavailable: {detail}"),
            Self::Corrupt(detail) => write!(formatter, "sandbox record unreadable: {detail}"),
        }
    }
}

impl std::error::Error for SandboxStoreError {}
