pub use nessa_routing_core::webhooks::{
    DeliveryError, Observation, Outcome, Phase, MAX_ATTEMPTS,
};
use nessa_routing_core::webhooks::DeliveryState;
use uuid::Uuid;

/// Immutable delivery value. A transition returns the replacement to save;
/// returning it is not a storage acknowledgement or a network effect.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Delivery {
    id: Uuid,
    state: DeliveryState,
}

impl Delivery {
    /// Restore the current durable shape through live-transition invariants.
    /// Infrastructure refuses a malformed row rather than resetting it.
    pub(crate) fn restore(
        id: Uuid,
        epoch: u64,
        phase: Phase,
        attempts: u8,
        timestamp_ms: Option<u64>,
    ) -> Result<Self, DeliveryError> {
        let state = DeliveryState::restore(epoch, phase, attempts, timestamp_ms)?;
        Ok(Self { id, state })
    }

    pub fn queued(id: Uuid, epoch: u64) -> Self {
        Self {
            id,
            state: DeliveryState::queued(epoch),
        }
    }

    pub fn id(&self) -> Uuid {
        self.id
    }
    pub fn epoch(&self) -> u64 {
        self.state.epoch()
    }
    pub fn phase(&self) -> Phase {
        self.state.phase()
    }
    pub fn attempts(&self) -> u8 {
        self.state.attempts()
    }
    pub fn timestamp_ms(&self) -> Option<u64> {
        self.state.timestamp_ms()
    }

    /// Call while holding the current grant and registration permits. This
    /// checks the pinned revision, not permission: Cedar owns permission.
    /// Save the returned Sending transition before any POST byte.
    pub fn admit(&self, current_epoch: u64, now_ms: u64) -> Result<Self, DeliveryError> {
        Ok(Self {
            id: self.id,
            state: self.state.admit(current_epoch, now_ms)?,
        })
    }

    /// Resolve a live attempt. Retryable errors can have produced remote
    /// effects; recipients deduplicate by delivery id. This is not exactly once.
    pub fn observed(&self, observation: Observation, now_ms: u64) -> Result<Self, DeliveryError> {
        Ok(Self {
            id: self.id,
            state: self.state.observed(observation, now_ms)?,
        })
    }

    /// The admitted attempt never invoked transport (for example its absolute
    /// authority lifetime ended during the durable Sending acknowledgement).
    pub fn not_dispatched(&self) -> Result<Self, DeliveryError> {
        Ok(Self {
            id: self.id,
            state: self.state.not_dispatched()?,
        })
    }

    /// Restart has no observation for Sending. It records Unknown and does
    /// not infer either remote success or a safe retry from a lost response.
    pub fn recovered(&self) -> Self {
        Self {
            id: self.id,
            state: self.state.recovered(),
        }
    }

    /// Refuse work before dispatch (grant removed, epoch changed or credential
    /// stopped). An already Sending attempt resolves from its own observation.
    pub fn refused(&self) -> Result<Self, DeliveryError> {
        Ok(Self {
            id: self.id,
            state: self.state.refused()?,
        })
    }
}
