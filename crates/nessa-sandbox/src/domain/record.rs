use nessa_deployment::StoreIncarnation;

use super::{Generation, InstanceKey, InstanceNonce, ProviderKind, SandboxId, SnapshotRef};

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
