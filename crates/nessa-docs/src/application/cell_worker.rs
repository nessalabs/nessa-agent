use super::ports::DocLeases;
use crate::domain::{DocId, DocLeaseGrant, LeaseEpoch, LeaseRefusal, WorkerId};
use nessa_docs_core::shard_ring::{doc_worker_for, CellRouter};
use nessa_timer::WallClock;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
};

use tokio::sync::{Mutex as AsyncMutex, RwLock};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CellRouteError {
    RedirectShard { expected: u32, actual: u32 },
    HeldByOther { owner: WorkerId, expires_at_ms: u64 },
    UnknownCell { organization: Box<str> },
    InvalidShardConfig,
    Draining,
    Lease(LeaseRefusal),
}

impl From<LeaseRefusal> for CellRouteError {
    fn from(error: LeaseRefusal) -> Self {
        match error {
            LeaseRefusal::HeldByOther {
                owner,
                expires_at_ms,
            } => Self::HeldByOther {
                owner,
                expires_at_ms,
            },
            other => Self::Lease(other),
        }
    }
}

struct HeldSlot {
    gate: Arc<AsyncMutex<()>>,
    grant: Option<DocLeaseGrant>,
    releasing: bool,
}

pub struct CellWorker {
    worker_id: WorkerId,
    shard_index: u32,
    shard_count: u32,
    lease_ttl_ms: u64,
    leases: Arc<dyn DocLeases>,
    clock: Arc<dyn WallClock>,
    lifecycle: RwLock<bool>,
    held: Mutex<HashMap<DocId, HeldSlot>>,
}

impl CellWorker {
    pub fn new(
        worker_id: WorkerId,
        shard_index: u32,
        shard_count: u32,
        lease_ttl_ms: u64,
        leases: Arc<dyn DocLeases>,
        clock: Arc<dyn WallClock>,
    ) -> Result<Self, CellRouteError> {
        if shard_count == 0 || shard_index >= shard_count || lease_ttl_ms == 0 {
            return Err(CellRouteError::InvalidShardConfig);
        }
        Ok(Self {
            worker_id,
            shard_index,
            shard_count,
            lease_ttl_ms,
            leases,
            clock,
            lifecycle: RwLock::new(false),
            held: Mutex::new(HashMap::new()),
        })
    }

    pub fn worker_id(&self) -> &WorkerId {
        &self.worker_id
    }

    pub fn shard_index(&self) -> u32 {
        self.shard_index
    }

    pub fn owns_shard(&self, doc: &DocId) -> bool {
        doc_worker_for(doc.as_str(), self.shard_count) == Some(self.shard_index)
    }

    pub fn held_count(&self) -> usize {
        self.held
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .values()
            .filter(|slot| slot.grant.is_some() && !slot.releasing)
            .count()
    }

    pub async fn claim_room(&self, doc: &DocId) -> Result<DocLeaseGrant, CellRouteError> {
        let expected = doc_worker_for(doc.as_str(), self.shard_count)
            .ok_or(CellRouteError::InvalidShardConfig)?;
        if expected != self.shard_index {
            return Err(CellRouteError::RedirectShard {
                expected,
                actual: self.shard_index,
            });
        }
        self.acquire_or_renew(doc).await
    }

    pub async fn claim_room_failover(&self, doc: &DocId) -> Result<DocLeaseGrant, CellRouteError> {
        self.acquire_or_renew(doc).await
    }

    async fn acquire_or_renew(&self, doc: &DocId) -> Result<DocLeaseGrant, CellRouteError> {
        let draining = self.lifecycle.read().await;
        if *draining {
            return Err(CellRouteError::Draining);
        }
        let gate = {
            let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
            held.entry(doc.clone())
                .or_insert_with(|| HeldSlot {
                    gate: Arc::new(AsyncMutex::new(())),
                    grant: None,
                    releasing: false,
                })
                .gate
                .clone()
        };
        let _doc_guard = gate.lock().await;
        let now_ms = self.clock.now_ms();
        let existing_epoch = self
            .held
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(doc)
            .and_then(|slot| slot.grant.as_ref())
            .map(DocLeaseGrant::epoch);
        if let Some(epoch) = existing_epoch {
            if let Ok(renewed) = self
                .leases
                .renew(doc, &self.worker_id, epoch, now_ms, self.lease_ttl_ms)
                .await
            {
                let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
                if let Some(slot) = held.get_mut(doc) {
                    slot.grant = Some(renewed.clone());
                    slot.releasing = false;
                }
                return Ok(renewed);
            }
        }
        match self
            .leases
            .acquire(doc, &self.worker_id, now_ms, self.lease_ttl_ms)
            .await
        {
            Ok(grant) => {
                let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
                let slot = held.entry(doc.clone()).or_insert_with(|| HeldSlot {
                    gate: gate.clone(),
                    grant: None,
                    releasing: false,
                });
                let stale = slot
                    .grant
                    .as_ref()
                    .is_some_and(|current| current.epoch() > grant.epoch());
                if !stale {
                    slot.grant = Some(grant.clone());
                    slot.releasing = false;
                }
                Ok(grant)
            }
            Err(error) => {
                let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
                let should_remove = held
                    .get(doc)
                    .is_some_and(|slot| slot.grant.is_none() && Arc::strong_count(&slot.gate) == 2);
                if should_remove {
                    held.remove(doc);
                }
                Err(error.into())
            }
        }
    }

    pub async fn verify_held(&self, doc: &DocId) -> Result<LeaseEpoch, CellRouteError> {
        let existing = self
            .held
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(doc)
            .filter(|slot| !slot.releasing)
            .and_then(|slot| slot.grant.clone());
        let Some(grant) = existing else {
            return Err(CellRouteError::Lease(LeaseRefusal::Fenced));
        };
        let now_ms = self.clock.now_ms();
        match self
            .leases
            .verify(doc, &self.worker_id, grant.epoch(), now_ms)
            .await
        {
            Ok(()) => Ok(grant.epoch()),
            Err(LeaseRefusal::Fenced) => {
                self.evict_if_epoch(doc, grant.epoch());
                Err(CellRouteError::Lease(LeaseRefusal::Fenced))
            }
            Err(other) => Err(other.into()),
        }
    }

    pub async fn renew_all(&self) -> (usize, Vec<DocId>) {
        let (renewed, evicted) = self.renew_all_with_epochs().await;
        (renewed, evicted.into_iter().map(|(doc, _)| doc).collect())
    }

    pub async fn renew_all_with_epochs(&self) -> (usize, Vec<(DocId, LeaseEpoch)>) {
        let snapshot: Vec<(DocId, LeaseEpoch, bool)> = self
            .held
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter_map(|(doc, slot)| {
                slot.grant
                    .as_ref()
                    .map(|g| (doc.clone(), g.epoch(), slot.releasing))
            })
            .collect();
        let now_ms = self.clock.now_ms();
        let mut renewed = 0usize;
        let mut evicted = Vec::new();
        for (doc, epoch, releasing) in snapshot {
            if releasing {
                let _ = self.release_room_inner(&doc, Some(epoch), true).await;
                continue;
            }
            match self
                .leases
                .renew(&doc, &self.worker_id, epoch, now_ms, self.lease_ttl_ms)
                .await
            {
                Ok(grant) => {
                    let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
                    if let Some(slot) = held.get_mut(&doc) {
                        if !slot.releasing
                            && slot.grant.as_ref().map(DocLeaseGrant::epoch) == Some(epoch)
                        {
                            slot.grant = Some(grant);
                        }
                    }
                    renewed += 1;
                }
                Err(LeaseRefusal::Fenced) => {
                    self.evict_if_epoch(&doc, epoch);
                    evicted.push((doc, epoch));
                }
                Err(_) => {}
            }
        }
        (renewed, evicted)
    }

    pub fn mark_releasing_epoch(&self, doc: &DocId, expected: LeaseEpoch) {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(slot) = held.get_mut(doc) {
            if slot.grant.as_ref().map(DocLeaseGrant::epoch) == Some(expected) {
                slot.releasing = true;
            }
        }
    }

    pub async fn release_room(&self, doc: &DocId) -> Result<(), CellRouteError> {
        self.release_room_inner(doc, None, false).await
    }

    pub async fn release_room_epoch(
        &self,
        doc: &DocId,
        expected: LeaseEpoch,
    ) -> Result<(), CellRouteError> {
        self.release_room_inner(doc, Some(expected), false).await
    }

    async fn release_room_inner(
        &self,
        doc: &DocId,
        expected: Option<LeaseEpoch>,
        only_if_releasing: bool,
    ) -> Result<(), CellRouteError> {
        let gate = {
            let held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
            held.get(doc).map(|slot| slot.gate.clone())
        };
        let Some(gate) = gate else {
            return Ok(());
        };
        let _doc_guard = gate.lock().await;
        let epoch = {
            let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
            let Some(slot) = held.get_mut(doc) else {
                return Ok(());
            };
            if only_if_releasing && !slot.releasing {
                return Ok(());
            }
            let Some(epoch) = slot.grant.as_ref().map(DocLeaseGrant::epoch) else {
                if Arc::strong_count(&slot.gate) == 2 {
                    held.remove(doc);
                }
                return Ok(());
            };
            if expected.is_some_and(|want| want != epoch) {
                return Ok(());
            }
            slot.releasing = true;
            epoch
        };
        match self.leases.release(doc, &self.worker_id, epoch).await {
            Ok(()) | Err(LeaseRefusal::Fenced | LeaseRefusal::HeldByOther { .. }) => {
                let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
                if let Some(slot) = held.get_mut(doc) {
                    if slot.grant.as_ref().map(DocLeaseGrant::epoch) == Some(epoch) {
                        slot.grant = None;
                        slot.releasing = false;
                    }
                    if slot.grant.is_none() && Arc::strong_count(&slot.gate) == 2 {
                        held.remove(doc);
                    }
                }
                Ok(())
            }
            Err(error) => Err(error.into()),
        }
    }

    pub async fn drain(&self) -> usize {
        {
            let mut draining = self.lifecycle.write().await;
            *draining = true;
        }
        let snapshot: Vec<(DocId, LeaseEpoch)> = self
            .held
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter_map(|(doc, slot)| slot.grant.as_ref().map(|g| (doc.clone(), g.epoch())))
            .collect();
        let mut released = 0usize;
        for (doc, epoch) in snapshot {
            match self.leases.release(&doc, &self.worker_id, epoch).await {
                Ok(()) => {
                    self.evict_if_epoch(&doc, epoch);
                    released += 1;
                }
                Err(LeaseRefusal::Fenced | LeaseRefusal::HeldByOther { .. }) => {
                    self.evict_if_epoch(&doc, epoch);
                }
                Err(LeaseRefusal::Unavailable(_) | LeaseRefusal::InvalidTtl) => {}
            }
        }
        released
    }

    fn evict_if_epoch(&self, doc: &DocId, epoch: LeaseEpoch) {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        let matches = held
            .get(doc)
            .and_then(|slot| slot.grant.as_ref())
            .is_some_and(|grant| grant.epoch() == epoch);
        if matches {
            let remove_slot = held
                .get(doc)
                .is_some_and(|slot| Arc::strong_count(&slot.gate) == 1);
            if remove_slot {
                held.remove(doc);
            } else if let Some(slot) = held.get_mut(doc) {
                slot.grant = None;
                slot.releasing = false;
            }
        }
    }
}

pub struct CellCluster {
    router: CellRouter,
    cells: HashMap<Box<str>, Vec<Arc<CellWorker>>>,
}

impl CellCluster {
    pub fn new(router: CellRouter) -> Self {
        Self {
            router,
            cells: HashMap::new(),
        }
    }

    pub fn add_cell(&mut self, cell_name: impl Into<Box<str>>, workers: Vec<Arc<CellWorker>>) {
        self.cells.insert(cell_name.into(), workers);
    }

    pub fn route_worker(
        &self,
        organization_id: &str,
        doc: &DocId,
    ) -> Result<Arc<CellWorker>, CellRouteError> {
        let Some(cell_name) = self.router.cell_for_org(organization_id) else {
            return Err(CellRouteError::UnknownCell {
                organization: organization_id.into(),
            });
        };
        let Some(workers) = self.cells.get(cell_name) else {
            return Err(CellRouteError::UnknownCell {
                organization: organization_id.into(),
            });
        };
        let count = u32::try_from(workers.len()).map_err(|_| CellRouteError::InvalidShardConfig)?;
        let shard =
            doc_worker_for(doc.as_str(), count).ok_or(CellRouteError::InvalidShardConfig)?;
        workers
            .get(shard as usize)
            .cloned()
            .ok_or(CellRouteError::InvalidShardConfig)
    }

    pub async fn claim_for_org(
        &self,
        organization_id: &str,
        doc: &DocId,
    ) -> Result<(Arc<CellWorker>, DocLeaseGrant), CellRouteError> {
        let worker = self.route_worker(organization_id, doc)?;
        let grant = worker.claim_room(doc).await?;
        Ok((worker, grant))
    }
}
