use nessa_routing_core::webhooks::DeliveryState;
pub use nessa_routing_core::webhooks::{DeliveryError, Observation, Outcome, Phase, MAX_ATTEMPTS};
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Delivery {
    id: Uuid,
    state: DeliveryState,
}

impl Delivery {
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

    pub fn admit(&self, current_epoch: u64, now_ms: u64) -> Result<Self, DeliveryError> {
        Ok(Self {
            id: self.id,
            state: self.state.admit(current_epoch, now_ms)?,
        })
    }

    pub fn observed(&self, observation: Observation, now_ms: u64) -> Result<Self, DeliveryError> {
        Ok(Self {
            id: self.id,
            state: self.state.observed(observation, now_ms)?,
        })
    }

    pub fn not_dispatched(&self) -> Result<Self, DeliveryError> {
        Ok(Self {
            id: self.id,
            state: self.state.not_dispatched()?,
        })
    }

    pub fn recovered(&self) -> Self {
        Self {
            id: self.id,
            state: self.state.recovered(),
        }
    }

    pub fn refused(&self) -> Result<Self, DeliveryError> {
        Ok(Self {
            id: self.id,
            state: self.state.refused()?,
        })
    }
}
