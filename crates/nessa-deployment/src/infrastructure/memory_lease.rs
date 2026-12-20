use crate::application::{
    DeploymentLease, Held, LeaderRoute, LeaseError, LeaseGrant, Published, Route,
};
use crate::{
    IdentityError, Incarnation, LeaseTerm, RelayAddress, ReplicaId, SlotId, StoreIncarnation,
};
use async_trait::async_trait;
use nessa_deployment_core::{LeaseKeepAlive, LeaseStateCore};
use nessa_timer::clock;
use nessa_timer::clock::Instant;
use std::{collections::HashMap, sync::Mutex, time::Duration};

pub struct MemoryLease {
    ttl: Duration,
    state: Mutex<State>,
}

struct State {
    origin: Option<Instant>,
    lease: LeaseStateCore<ReplicaId>,
    store: StoreIncarnation,
    incarnations: HashMap<SlotId, u64>,
    route: Option<Route>,
    unavailable: bool,
}

impl State {
    fn tick(&mut self, now: Instant) -> u64 {
        let base = *self.origin.get_or_insert(now);
        now.saturating_duration_since(base)
            .as_nanos()
            .min(u64::MAX as u128) as u64
    }
}

fn duration_ticks(duration: Duration) -> u64 {
    duration.as_nanos().min(u64::MAX as u128) as u64
}

impl MemoryLease {
    pub fn new(ttl: Duration) -> Self {
        let store = super::fresh_incarnation().expect("the system random source is readable");
        Self {
            ttl,
            state: Mutex::new(State {
                origin: None,
                lease: LeaseStateCore::new(),
                store,
                incarnations: HashMap::new(),
                route: None,
                unavailable: false,
            }),
        }
    }

    pub fn adopt_restore(&self, store: StoreIncarnation) {
        let mut state = self.state();
        state.store = store;
        state.lease.clear_holder();
        state.route = None;
    }

    pub fn term(&self) -> Option<LeaseTerm> {
        let state = self.state();
        Some(LeaseTerm {
            store: state.store,
            epoch: state.lease.current_epoch()?,
        })
    }

    pub(crate) fn restore_if_live(
        &self,
        grant: &LeaseGrant,
        writing: bool,
        ready: impl FnOnce() -> bool,
    ) -> std::io::Result<Option<StoreIncarnation>> {
        let mut state = self.state();
        let now = state.tick(clock::now());
        if !state.lease.holds(&grant.replica, grant.epoch, now) {
            return Ok(None);
        }
        if state.store != grant.store || !ready() || !writing {
            return Ok(Some(state.store));
        }
        let store = super::fresh_incarnation()?;
        state.store = store;
        state.route = None;
        state
            .lease
            .renew_if_held(&grant.replica, grant.epoch, now, duration_ticks(self.ttl));
        Ok(Some(store))
    }

    pub(crate) fn recreate_if_free(
        &self,
        floor: u64,
    ) -> std::io::Result<Option<(Option<LeaseTerm>, u64)>> {
        let mut state = self.state();
        let now = state.tick(clock::now());
        let Some((before_epoch, next_epoch)) = state
            .lease
            .recreate_if_free(floor, now)
            .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?
        else {
            return Ok(None);
        };
        let before = before_epoch.map(|epoch| LeaseTerm {
            store: state.store,
            epoch,
        });
        let store = super::fresh_incarnation()?;
        state.store = store;
        state.route = None;
        Ok(Some((before, next_epoch.get())))
    }

    pub fn set_unavailable(&self, unavailable: bool) {
        self.state().unavailable = unavailable;
    }

    pub fn epoch(&self) -> u64 {
        self.state().lease.epoch()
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
        let next_value = next.checked_add(1).ok_or_else(|| {
            LeaseError::Corrupt(
                IdentityError::Exhausted {
                    field: "incarnation",
                }
                .to_string(),
            )
        })?;
        *next = next_value;
        let incarnation =
            Incarnation::new(next_value).map_err(|error| LeaseError::Corrupt(error.to_string()))?;
        Ok(ReplicaId::new(slot.clone(), incarnation))
    }

    async fn acquire(&self, replica: &ReplicaId) -> Result<Option<LeaseGrant>, LeaseError> {
        let mut state = self.open()?;
        let now = state.tick(clock::now());
        let Some(epoch) = state
            .lease
            .acquire(replica.clone(), now, duration_ticks(self.ttl))
            .map_err(|error| LeaseError::Corrupt(error.to_string()))?
        else {
            return Ok(None);
        };
        Ok(Some(LeaseGrant {
            replica: replica.clone(),
            epoch,
            ttl: self.ttl,
            store: state.store,
        }))
    }

    async fn keep_alive(&self, grant: &LeaseGrant) -> Result<Held, LeaseError> {
        let mut state = self.open()?;
        let now = state.tick(clock::now());
        Ok(
            match state
                .lease
                .keep_alive(&grant.replica, grant.epoch, now, duration_ticks(self.ttl))
            {
                LeaseKeepAlive::Yours => Held::Yours,
                LeaseKeepAlive::Expired { overdue } => Held::Expired {
                    overdue: Duration::from_nanos(overdue),
                },
                LeaseKeepAlive::Lost { holder } => Held::Lost { holder },
            },
        )
    }

    async fn release(&self, grant: &LeaseGrant) -> Result<(), LeaseError> {
        let mut state = self.open()?;
        state.lease.release(&grant.replica, grant.epoch);
        Ok(())
    }
}

#[async_trait]
impl LeaderRoute for MemoryLease {
    async fn publish(
        &self,
        grant: &LeaseGrant,
        address: &RelayAddress,
    ) -> Result<Published, LeaseError> {
        let mut state = self.open()?;
        let now = state.tick(clock::now());
        if !state.lease.holds(&grant.replica, grant.epoch, now) {
            return Ok(Published::Refused);
        }
        state.route = Some(Route {
            slot: grant.replica.slot().clone(),
            address: address.clone(),
            epoch: grant.epoch,
        });
        Ok(Published::Landed)
    }

    async fn route(&self) -> Result<Option<Route>, LeaseError> {
        Ok(self.open()?.route.clone())
    }
}
