//! A lease kept in memory, for tests and for the contract suite's reference.
use crate::application::{DeploymentLease, Held, LeaseError, LeaseGrant};
use crate::{Epoch, Incarnation, ReplicaId, SlotId};
use async_trait::async_trait;
use nessa_timer::clock;
use std::{collections::HashMap, sync::Mutex, time::Duration};
use tokio::time::Instant;

pub struct MemoryLease {
    ttl: Duration,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    epoch: u64,
    holder: Option<(ReplicaId, Instant)>,
    incarnations: HashMap<SlotId, u64>,
    unavailable: bool,
}

impl MemoryLease {
    pub fn new(ttl: Duration) -> Self {
        Self {
            ttl,
            state: Mutex::default(),
        }
    }

    /// Make every call fail as if the store could not be reached.
    pub fn set_unavailable(&self, unavailable: bool) {
        self.state().unavailable = unavailable;
    }

    /// The highest epoch granted so far.
    pub fn epoch(&self) -> u64 {
        self.state().epoch
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn open(&self) -> Result<std::sync::MutexGuard<'_, State>, LeaseError> {
        let state = self.state();
        if state.unavailable {
            return Err(LeaseError::Unavailable(
                "memory lease set unavailable".into(),
            ));
        }
        Ok(state)
    }
}

#[async_trait]
impl DeploymentLease for MemoryLease {
    async fn join(&self, slot: &SlotId) -> Result<ReplicaId, LeaseError> {
        let mut state = self.open()?;
        let next = state.incarnations.entry(slot.clone()).or_insert(0);
        *next += 1;
        let incarnation =
            Incarnation::new(*next).map_err(|error| LeaseError::Corrupt(error.to_string()))?;
        Ok(ReplicaId::new(slot.clone(), incarnation))
    }

    async fn acquire(&self, replica: &ReplicaId) -> Result<Option<LeaseGrant>, LeaseError> {
        let mut state = self.open()?;
        let now = clock::now();
        if state
            .holder
            .as_ref()
            .is_some_and(|(_, deadline)| *deadline > now)
        {
            return Ok(None);
        }
        state.epoch += 1;
        let epoch =
            Epoch::new(state.epoch).map_err(|error| LeaseError::Corrupt(error.to_string()))?;
        state.holder = Some((replica.clone(), now + self.ttl));
        Ok(Some(LeaseGrant {
            replica: replica.clone(),
            epoch,
            ttl: self.ttl,
        }))
    }

    async fn keep_alive(&self, grant: &LeaseGrant) -> Result<Held, LeaseError> {
        let mut state = self.open()?;
        let now = clock::now();
        let epoch = state.epoch;
        match state.holder.as_mut() {
            Some((holder, deadline))
                if epoch == grant.epoch.get() && *holder == grant.replica && *deadline > now =>
            {
                *deadline = now + self.ttl;
                Ok(Held::Yours)
            }
            _ => Ok(Held::Lost),
        }
    }

    async fn release(&self, grant: &LeaseGrant) -> Result<(), LeaseError> {
        let mut state = self.open()?;
        let epoch = state.epoch;
        if epoch == grant.epoch.get()
            && state
                .holder
                .as_ref()
                .is_some_and(|(holder, _)| *holder == grant.replica)
        {
            state.holder = None;
        }
        Ok(())
    }
}
