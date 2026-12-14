use crate::application::{
    DeploymentLease, Held, LeaderRoute, LeaseError, LeaseGrant, Published, Route,
};
use crate::{Epoch, Incarnation, LeaseTerm, RelayAddress, ReplicaId, SlotId, StoreIncarnation};
use async_trait::async_trait;
use nessa_timer::clock;
use nessa_timer::clock::Instant;
use std::{collections::HashMap, sync::Mutex, time::Duration};

pub struct MemoryLease {
    ttl: Duration,
    state: Mutex<State>,
}

struct State {
    epoch: u64,
    store: StoreIncarnation,
    holder: Option<(ReplicaId, Instant)>,
    incarnations: HashMap<SlotId, u64>,
    route: Option<Route>,
    unavailable: bool,
}

impl MemoryLease {
    pub fn new(ttl: Duration) -> Self {
        let store = super::fresh_incarnation().expect("the system random source is readable");
        Self {
            ttl,
            state: Mutex::new(State {
                epoch: 0,
                store,
                holder: None,
                incarnations: HashMap::new(),
                route: None,
                unavailable: false,
            }),
        }
    }

    pub fn adopt_restore(&self, store: StoreIncarnation) {
        let mut state = self.state();
        state.store = store;
        state.holder = None;
        state.route = None;
    }

    pub fn term(&self) -> Option<LeaseTerm> {
        let state = self.state();
        Some(LeaseTerm {
            store: state.store,
            epoch: Epoch::new(state.epoch).ok()?,
        })
    }

    pub(crate) fn restore_if_live(
        &self,
        grant: &LeaseGrant,
        writing: bool,
        ready: impl FnOnce() -> bool,
    ) -> std::io::Result<Option<StoreIncarnation>> {
        let mut state = self.state();
        let now = clock::now();
        let live = state.epoch == grant.epoch.get()
            && state
                .holder
                .as_ref()
                .is_some_and(|(holder, deadline)| *holder == grant.replica && *deadline > now);
        if !live {
            return Ok(None);
        }
        if state.store != grant.store || !ready() || !writing {
            return Ok(Some(state.store));
        }
        let store = super::fresh_incarnation()?;
        state.store = store;
        state.route = None;
        state.holder = Some((grant.replica.clone(), now + self.ttl));
        Ok(Some(store))
    }

    pub(crate) fn recreate_if_free(
        &self,
        floor: u64,
    ) -> std::io::Result<Option<(Option<LeaseTerm>, u64)>> {
        let mut state = self.state();
        let now = clock::now();
        if state
            .holder
            .as_ref()
            .is_some_and(|(_, deadline)| *deadline > now)
        {
            return Ok(None);
        }
        let before = Epoch::new(state.epoch).ok().map(|epoch| LeaseTerm {
            store: state.store,
            epoch,
        });
        let store = super::fresh_incarnation()?;
        state.epoch = state.epoch.max(floor) + 1;
        state.store = store;
        state.holder = None;
        state.route = None;
        Ok(Some((before, state.epoch)))
    }

    pub fn set_unavailable(&self, unavailable: bool) {
        self.state().unavailable = unavailable;
    }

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
            store: state.store,
        }))
    }

    async fn keep_alive(&self, grant: &LeaseGrant) -> Result<Held, LeaseError> {
        let mut state = self.open()?;
        let now = clock::now();
        let epoch = state.epoch;
        match state.holder.as_mut() {
            Some((holder, deadline)) if epoch == grant.epoch.get() && *holder == grant.replica => {
                if *deadline > now {
                    *deadline = now + self.ttl;
                    Ok(Held::Yours)
                } else {
                    Ok(Held::Expired {
                        overdue: now.saturating_duration_since(*deadline),
                    })
                }
            }
            Some((holder, deadline)) if *deadline > now => Ok(Held::Lost {
                holder: Some(holder.clone()),
            }),
            _ => Ok(Held::Lost { holder: None }),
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

#[async_trait]
impl LeaderRoute for MemoryLease {
    async fn publish(
        &self,
        grant: &LeaseGrant,
        address: &RelayAddress,
    ) -> Result<Published, LeaseError> {
        let mut state = self.open()?;
        let now = clock::now();
        let holds = state.epoch == grant.epoch.get()
            && state
                .holder
                .as_ref()
                .is_some_and(|(holder, deadline)| *holder == grant.replica && *deadline > now);
        if !holds {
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
