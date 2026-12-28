use nessa_auth_ports::domain::{Initiator, PrincipalId, RevocationCause};
use uuid::Uuid;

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExpiryObserver {
    Owner(PrincipalId),
    Delivery(Uuid),
    Source(Uuid),
    Restart,
}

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegistrationLifecycle {
    inner: RegistrationLifecycleCore<StopObservation>,
}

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
    pub fn retains_queued(&self) -> bool {
        self.inner.retains_queued()
    }
    pub fn stopped(&self) -> Option<&StopObservation> {
        self.inner.stopped()
    }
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
    pub fn stop_observed(&self) -> Result<(Self, Option<LifecycleChange>), LifecycleError> {
        let (inner, change) = self.inner.stop_observed()?;
        Ok((
            Self { inner },
            change.map(|inner| LifecycleChange { inner }),
        ))
    }
}
