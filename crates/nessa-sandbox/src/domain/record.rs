use nessa_deployment_core::StoreIncarnation;
use nessa_sandbox_core::SandboxRecordCore;
pub use nessa_sandbox_core::SandboxState;

use super::{Generation, InstanceKey, ProviderKind, SandboxId, SnapshotRef};

pub(crate) type CoreSandboxRecord = SandboxRecordCore<SandboxId, String, StoreIncarnation, String>;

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

    pub(crate) fn to_core(&self) -> CoreSandboxRecord {
        SandboxRecordCore {
            sandbox: self.sandbox.clone(),
            conversation: self.conversation.clone(),
            store: self.store,
            generation: self.generation,
            state: self.state,
            snapshot: self.snapshot.clone(),
            provider: self.provider,
            spec_digest: self.spec_digest,
            last_active_ms: self.last_active_ms,
        }
    }
}

impl From<CoreSandboxRecord> for SandboxRecord {
    fn from(core: CoreSandboxRecord) -> Self {
        Self {
            sandbox: core.sandbox,
            conversation: core.conversation,
            store: core.store,
            generation: core.generation,
            state: core.state,
            snapshot: core.snapshot,
            provider: core.provider,
            spec_digest: core.spec_digest,
            last_active_ms: core.last_active_ms,
        }
    }
}
