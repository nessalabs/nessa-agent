use crate::application::{PlacementError, PlacementFeed, PlacementStore, PlacementUpdates};
use crate::{
    alias_allowed, apply, CellPlacement, DeploymentPlacement, HostName, PlacementEpoch,
    PlacementSnapshot, PlacementUpdate, ReplicaWeight, RouteAddress, RouteKey, MAX_CELL_REPLICAS,
};
use async_trait::async_trait;
use futures_util::{stream, StreamExt};
use nessa_deployment_core::{CellId, DeploymentId, SlotId};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard};
use tokio::sync::broadcast::{self, error::RecvError};

pub struct MemoryPlacement {
    domain: HostName,
    state: Arc<Mutex<State>>,
    updates: broadcast::Sender<PlacementUpdate>,
}

fn locked(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn replay(snapshot: &PlacementSnapshot) -> VecDeque<PlacementUpdate> {
    let cells = snapshot.cells.values().cloned().map(PlacementUpdate::Cell);
    let placed = snapshot
        .deployments
        .values()
        .cloned()
        .map(PlacementUpdate::Deployment);
    let removed = snapshot
        .removed
        .iter()
        .map(|(deployment, epoch)| PlacementUpdate::Removed {
            deployment: deployment.clone(),
            epoch: *epoch,
        });
    let keys = snapshot
        .keys
        .iter()
        .map(|(key, deployment)| PlacementUpdate::Key {
            key: key.clone(),
            deployment: deployment.clone(),
        });
    cells.chain(placed).chain(removed).chain(keys).collect()
}

#[derive(Default)]
struct State {
    sequence: u64,
    snapshot: PlacementSnapshot,
}

impl MemoryPlacement {
    pub fn new(buffer: usize, domain: HostName) -> Self {
        Self {
            domain,
            state: Arc::default(),
            updates: broadcast::channel(buffer.max(1)).0,
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        locked(&self.state)
    }

    fn commit(
        &self,
        state: &mut State,
        update: impl FnOnce(PlacementEpoch) -> PlacementUpdate,
    ) -> Result<PlacementEpoch, PlacementError> {
        let epoch = PlacementEpoch::new(state.sequence + 1)
            .map_err(|error| PlacementError::Corrupt(error.to_string()))?;
        state.sequence = epoch.get();
        let update = update(epoch);
        apply(&mut state.snapshot, update.clone());
        let _ = self.updates.send(update);
        Ok(epoch)
    }

    fn bind(&self, key: RouteKey, deployment: &DeploymentId) -> Result<(), PlacementError> {
        let mut state = self.state();
        if !state.snapshot.deployments.contains_key(deployment) {
            return Err(PlacementError::NotFound);
        }
        match state.snapshot.keys.get(&key) {
            Some(owner) if owner == deployment => Ok(()),
            Some(_) => Err(PlacementError::Taken),
            None => self
                .commit(&mut state, |_| PlacementUpdate::Key {
                    key,
                    deployment: deployment.clone(),
                })
                .map(|_| ()),
        }
    }
}

fn cell_at(
    snapshot: &PlacementSnapshot,
    cell: &CellId,
    expected: Option<PlacementEpoch>,
) -> Result<Vec<ReplicaWeight>, PlacementError> {
    match (snapshot.cells.get(cell), expected) {
        (None, None) => Ok(Vec::new()),
        (None, Some(_)) => Err(PlacementError::NotFound),
        (Some(known), expected) if Some(known.epoch) == expected => Ok(known.replicas.clone()),
        (Some(known), _) => Err(PlacementError::Stale { epoch: known.epoch }),
    }
}

#[async_trait]
impl PlacementStore for MemoryPlacement {
    async fn replica(
        &self,
        cell: &CellId,
        replica: &SlotId,
        address: &RouteAddress,
        expected: Option<PlacementEpoch>,
    ) -> Result<PlacementEpoch, PlacementError> {
        let mut state = self.state();
        let mut replicas = cell_at(&state.snapshot, cell, expected)?;
        let full = replicas.len() >= MAX_CELL_REPLICAS;
        match replicas.iter_mut().find(|one| &one.replica == replica) {
            Some(known) => known.address = address.clone(),
            None if full => return Err(PlacementError::Full),
            None => replicas.push(ReplicaWeight {
                replica: replica.clone(),
                address: address.clone(),
                weight: 0,
            }),
        }
        replicas.sort_by(|left, right| left.replica.cmp(&right.replica));
        self.commit(&mut state, |epoch| {
            PlacementUpdate::Cell(CellPlacement {
                cell: cell.clone(),
                epoch,
                replicas,
            })
        })
    }

    async fn set_weight(
        &self,
        cell: &CellId,
        replica: &SlotId,
        weight: u16,
        expected: PlacementEpoch,
    ) -> Result<PlacementEpoch, PlacementError> {
        let mut state = self.state();
        let mut replicas = cell_at(&state.snapshot, cell, Some(expected))?;
        let known = replicas
            .iter_mut()
            .find(|one| &one.replica == replica)
            .ok_or(PlacementError::NotFound)?;
        known.weight = weight;
        self.commit(&mut state, |epoch| {
            PlacementUpdate::Cell(CellPlacement {
                cell: cell.clone(),
                epoch,
                replicas,
            })
        })
    }

    async fn place(
        &self,
        deployment: &DeploymentId,
        cell: &CellId,
        expected: Option<PlacementEpoch>,
    ) -> Result<PlacementEpoch, PlacementError> {
        let mut state = self.state();
        match (state.snapshot.deployment_epoch(deployment), expected) {
            (known, expected) if known == expected => {}
            (Some(epoch), _) => return Err(PlacementError::Stale { epoch }),
            (None, _) => return Err(PlacementError::NotFound),
        }
        if !state.snapshot.cells.contains_key(cell) {
            return Err(PlacementError::NotFound);
        }
        self.commit(&mut state, |epoch| {
            PlacementUpdate::Deployment(DeploymentPlacement {
                deployment: deployment.clone(),
                cell: cell.clone(),
                epoch,
            })
        })
    }

    async fn remove(
        &self,
        deployment: &DeploymentId,
        expected: PlacementEpoch,
    ) -> Result<PlacementEpoch, PlacementError> {
        let mut state = self.state();
        match state.snapshot.deployments.get(deployment) {
            Some(placed) if placed.epoch == expected => {}
            Some(placed) => {
                return Err(PlacementError::Stale {
                    epoch: placed.epoch,
                })
            }
            None => return Err(PlacementError::NotFound),
        }
        self.commit(&mut state, |epoch| PlacementUpdate::Removed {
            deployment: deployment.clone(),
            epoch,
        })
    }

    async fn register_key(
        &self,
        deployment: &DeploymentId,
        public_key: [u8; 32],
    ) -> Result<(), PlacementError> {
        self.bind(RouteKey::NativeKey(public_key), deployment)
    }

    async fn alias(
        &self,
        alias: &HostName,
        deployment: &DeploymentId,
    ) -> Result<(), PlacementError> {
        if !alias_allowed(alias, &self.domain) {
            return Err(PlacementError::Taken);
        }
        self.bind(RouteKey::Host(alias.clone()), deployment)
    }
}

#[async_trait]
impl PlacementFeed for MemoryPlacement {
    async fn snapshot(&self) -> Result<PlacementSnapshot, PlacementError> {
        Ok(self.state().snapshot.clone())
    }

    fn watch(&self) -> PlacementUpdates {
        let watch = (
            self.updates.subscribe(),
            Arc::clone(&self.state),
            VecDeque::new(),
        );
        stream::unfold(watch, |(mut updates, state, mut ready)| async move {
            loop {
                if let Some(update) = ready.pop_front() {
                    return Some((update, (updates, state, ready)));
                }
                match updates.recv().await {
                    Ok(update) => return Some((update, (updates, state, ready))),
                    Err(RecvError::Lagged(_)) => ready = replay(&locked(&state).snapshot),
                    Err(RecvError::Closed) => return None,
                }
            }
        })
        .boxed()
    }

    async fn resolve(
        &self,
        key: &RouteKey,
        at_least: PlacementEpoch,
    ) -> Result<Option<DeploymentPlacement>, PlacementError> {
        let state = self.state();
        if state.sequence < at_least.get() {
            return Err(match PlacementEpoch::new(state.sequence) {
                Ok(epoch) => PlacementError::Stale { epoch },
                Err(_) => PlacementError::NotFound,
            });
        }
        Ok(state
            .snapshot
            .deployment_for(key)
            .and_then(|deployment| state.snapshot.deployments.get(deployment))
            .cloned())
    }
}
