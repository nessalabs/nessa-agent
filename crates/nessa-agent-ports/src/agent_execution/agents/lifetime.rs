//! Typed stop disposition for an Agent that participates in an ownership tree.
//!
//! ```text
//! SessionLifecycle -> OwnedLifetime seal
//!                  -> work permit, only while the seal is clear
//! ```
//!
//! The arrow is a read of the published seal, taken after the tree admission
//! scope and before the lifecycle lock. `Agent::close` stays attachment-only.
//! Host conversation close, disposal, deletion, and gateway retirement call
//! `OwnershipCoordinator::end_lifetime`.
#![deny(missing_docs)]

use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_domain::agent_execution::subagents::AgentLifetimeId;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};

use async_trait::async_trait;

/// Exact ownership target whose current lease may receive SDK cleanup evidence.
/// Resource cleanup may precede a graph close; the lease is checked by the
/// session owner. SDK-issued gates refuse stale installation identities.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnedCleanupScope {
    lifetime: AgentLifetimeId,
    session: SessionId,
}
impl OwnedCleanupScope {
    #[doc(hidden)]
    pub fn new(lifetime: AgentLifetimeId, session: SessionId) -> Self {
        Self { lifetime, session }
    }
    /// Minted target lifetime, including a cascaded child's own identity.
    pub fn lifetime(&self) -> &AgentLifetimeId {
        &self.lifetime
    }
    /// Session owned by that target; the writer must match it before publication.
    pub fn session(&self) -> &SessionId {
        &self.session
    }
}

/// Participation of one Agent in the ownership coordinator.
///
/// The coordinator retains the gate. The Agent retains this trait object and
/// does not retain the coordinator, so dropping the Agent cannot keep the
/// parent lifetime alive through a cycle.
#[async_trait]
pub trait OwnedLifetime: Send + Sync {
    /// Scope shared by reservation and ancestor close. Acquire it before the
    /// lifecycle lock and drop it before any await.
    fn admission_scope(&self) -> Arc<Mutex<()>>;
    /// Published seal. The lifecycle loads it without taking the tree scope.
    fn seal(&self) -> Arc<AtomicBool>;
    /// Published current cleanup owner. A custom gate without durable evidence
    /// support grants no authority to certify SDK resource cleanup.
    fn cleanup_scope(&self) -> Option<OwnedCleanupScope> {
        None
    }
    /// Whether descendants may still be admitted. `Acquire` pairs with the seal store.
    fn is_sealed(&self) -> bool {
        self.seal().load(Ordering::Acquire)
    }
    /// Seal synchronously and hand the descendant drain to an independent task.
    /// Must not take the lifecycle lock.
    fn seal_for_disposal(&self);
    /// Complete this Agent's attachment phase under the close that sealed it.
    /// A registered resource owner remains the authority for whole-lifetime
    /// release: its close consumes this Agent's result and any surrounding
    /// resources. Bare attachment-owned roots may publish their own observation.
    /// `released` confirms all of this Agent's owned resources, including its
    /// executable-use guard; a process outcome with release pending does not.
    /// `bare_owned_root_cannot_acknowledge_pending_executable_use_release` and
    /// `bare_root_pending_release_waits_for_real_receipt_in_both_close_modes`
    /// enforce this producer distinction at the real Agent/gate boundary.
    /// Returns after handing off the phase and scheduling reconciliation;
    /// it does not await the resource close that may be producing this callback.
    /// Audit and persistence outcomes belong to the coordinator's explicit close
    /// operation. The real Agent regressions
    /// `row_34_factory_gate_installs_on_real_agent_and_shared_close_refuses_attachment`
    /// and `row_35_failed_factory_revokes_stale_real_agent_attachment_authority`
    /// exercise this producer and observation ordering.
    async fn note_attachment(&self, released: bool, evidence_acknowledged: bool);
}
