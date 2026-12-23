//! Who lets each local harness process start: a binding asks before every
//! process it spawns and keeps the lease it gets for as long as the process
//! runs (docs/state/services/gateway/agent-accounts.md).
//!
//! ```text
//! open / delete ──▶ admit(purpose) ──▶ lease ──▶ spawn held ──▶ lease.spawned(group) ──▶ run
//!                                  └─▶ refused: no process
//! ```

use nessa_types::agents::launch::{OpeningLease, OpeningPurpose, OpeningRefusal};

/// Admits each local process a binding starts.
pub trait ProcessAdmission: Send + Sync {
    /// Admit one process started for `purpose`, or refuse it.
    ///
    /// # Errors
    /// The refusal's stable code; no process starts.
    fn admit(&self, purpose: OpeningPurpose) -> Result<Box<dyn OpeningLease>, OpeningRefusal>;
}
