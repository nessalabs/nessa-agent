//! Original credential-stop observations and immutable registration lifecycle.
//! Callers supply facts and times; this owner performs no policy or I/O.
use nessa_auth::domain::{Initiator, PrincipalId, RevocationCause};
use uuid::Uuid;

/// The canonical cause retained by a registration's first stop observation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StopReason {
    Revoked {
        initiator: Initiator,
        cause: RevocationCause,
    },
    Expired {
        observed_by: ExpiryObserver,
    },
}

/// The reader that first observed expiry, without inventing a human initiator.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExpiryObserver {
    Owner(PrincipalId),
    Delivery(Uuid),
    Source(Uuid),
    Restart,
}

/// One original cause/read time, identified durably by its registration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StopObservation {
    reason: StopReason,
    at_ms: u64,
}
impl StopObservation {
    pub fn new(reason: StopReason, at_ms: u64) -> Self {
        Self { reason, at_ms }
    }
    pub fn reason(&self) -> &StopReason {
        &self.reason
    }
    pub fn at_ms(&self) -> u64 {
        self.at_ms
    }
}

use nessa_routing_core::webhooks::{LifecycleChangeCore, RegistrationLifecycleCore};
pub use nessa_routing_core::webhooks::{LifecycleError, RegistrationPhase};

/// Validated replacement value. An observed expiry and a completed stop retain
/// the same original fact; neither a later reader nor cleanup changes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegistrationLifecycle {
    inner: RegistrationLifecycleCore<StopObservation>,
}

/// Application maps this returned evidence into its registration audit before
/// acknowledging the replacement. It is not itself persistence acknowledgement.
#[must_use]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LifecycleChange {
    inner: LifecycleChangeCore<StopObservation>,
}
impl LifecycleChange {
    pub fn before(&self) -> RegistrationPhase {
        self.inner.before()
    }
    pub fn after(&self) -> RegistrationPhase {
        self.inner.after()
    }
    pub fn observation(&self) -> &StopObservation {
        self.inner.observation()
    }
}
impl RegistrationLifecycle {
    pub fn active() -> Self {
        Self {
            inner: RegistrationLifecycleCore::active(),
        }
    }
    /// Restore the closed relationship, not independent nullable columns.
    pub fn restore(
        phase: RegistrationPhase,
        observation: Option<StopObservation>,
    ) -> Result<Self, LifecycleError> {
        let inner = RegistrationLifecycleCore::restore(phase, observation, |fact| {
            matches!(fact.reason(), StopReason::Expired { .. })
        })?;
        Ok(Self { inner })
    }
    pub fn phase(&self) -> RegistrationPhase {
        self.inner.phase()
    }
    pub fn observation(&self) -> Option<&StopObservation> {
        self.inner.observation()
    }
    /// A queued delivery has not begun. Stopping refuses it atomically; a late
    /// Sending outcome may still retain Retry and is a different relationship.
    /// This is lifecycle consistency, not permission to capture or send.
    pub fn retains_queued(&self) -> bool {
        self.inner.retains_queued()
    }
    pub fn stopped(&self) -> Option<&StopObservation> {
        self.inner.stopped()
    }
    /// Only the first read contributes a fact. A repeated read is a no-op.
    pub fn observe_expiry(
        &self,
        reader: ExpiryObserver,
        at_ms: u64,
    ) -> (Self, Option<LifecycleChange>) {
        let (inner, change) = self.inner.observe_expiry(|| {
            StopObservation::new(
                StopReason::Expired {
                    observed_by: reader,
                },
                at_ms,
            )
        });
        (
            Self { inner },
            change.map(|inner| LifecycleChange { inner }),
        )
    }
    /// Revocation supplies its actual actor/cause and local observation time.
    /// The original Auth command times remain in the retained record. A prior expiry fact wins
    /// registration cleanup; the auth revocation remains its own journal event.
    pub fn stop_revoked(
        &self,
        initiator: Initiator,
        cause: RevocationCause,
        at_ms: u64,
    ) -> (Self, Option<LifecycleChange>) {
        let (inner, change) = self
            .inner
            .stop_revoked(|| StopObservation::new(StopReason::Revoked { initiator, cause }, at_ms));
        (
            Self { inner },
            change.map(|inner| LifecycleChange { inner }),
        )
    }
    /// Expiry must first have an acknowledged original observation.
    pub fn stop_observed(&self) -> Result<(Self, Option<LifecycleChange>), LifecycleError> {
        let (inner, change) = self.inner.stop_observed()?;
        Ok((
            Self { inner },
            change.map(|inner| LifecycleChange { inner }),
        ))
    }
}
