use crate::ids::{Generation, InstanceKeyCore, InstanceNonce, SandboxId, SnapshotRefCore};
use crate::instance::ProviderKind;

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct SandboxRecordCore<
    S = SandboxId,
    C = String,
    St = [u8; 16],
    SnapId = String,
    D = [u8; 32],
> {
    pub sandbox: S,
    pub conversation: C,
    pub store: St,
    pub generation: Generation,
    pub state: SandboxState,
    pub snapshot: Option<SnapshotRefCore<SnapId, D>>,
    pub provider: ProviderKind,
    pub spec_digest: D,
    pub last_active_ms: u64,
}

impl<S: Clone, C, St: Copy, SnapId, D> SandboxRecordCore<S, C, St, SnapId, D> {
    pub fn instance_key(&self) -> InstanceKeyCore<S, St> {
        InstanceKeyCore {
            sandbox: self.sandbox.clone(),
            store: self.store,
            generation: self.generation,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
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
