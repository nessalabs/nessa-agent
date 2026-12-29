use super::ports::{DocClock, DocLeases};
use crate::domain::{DocId, DocLeaseGrant, LeaseEpoch, LeaseRefusal, WorkerId};
use nessa_docs_core::shard_ring::{doc_worker_for, CellRouter};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CellRouteError {
    RedirectShard { expected: u32, actual: u32 },
    HeldByOther { owner: WorkerId, expires_at_ms: u64 },
    UnknownCell { organization: Box<str> },
    InvalidShardConfig,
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

pub struct CellWorker {
    worker_id: WorkerId,
    shard_index: u32,
    shard_count: u32,
    lease_ttl_ms: u64,
    leases: Arc<dyn DocLeases>,
    clock: Arc<dyn DocClock>,
    held: Mutex<HashMap<DocId, DocLeaseGrant>>,
}

impl CellWorker {
    pub fn new(
        worker_id: WorkerId,
        shard_index: u32,
        shard_count: u32,
        lease_ttl_ms: u64,
        leases: Arc<dyn DocLeases>,
        clock: Arc<dyn DocClock>,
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
            held: Mutex::new(HashMap::new()),
        })
    }

    pub fn worker_id(&self) -> &WorkerId {
        &self.worker_id
    }

    pub fn shard_index(&self) -> u32 {
        self.shard_index
    }

    pub fn held_count(&self) -> usize {
        self.held
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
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
        let now_ms = self.clock.now_ms();
        let existing_epoch = self
            .held
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(doc)
            .map(DocLeaseGrant::epoch);
        if let Some(epoch) = existing_epoch {
            if let Ok(renewed) = self
                .leases
                .renew(doc, &self.worker_id, epoch, now_ms, self.lease_ttl_ms)
                .await
            {
                self.held
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .insert(doc.clone(), renewed.clone());
                return Ok(renewed);
            }
        }
        let grant = self
            .leases
            .acquire(doc, &self.worker_id, now_ms, self.lease_ttl_ms)
            .await?;
        self.held
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(doc.clone(), grant.clone());
        Ok(grant)
    }

    pub async fn verify_held(&self, doc: &DocId) -> Result<LeaseEpoch, CellRouteError> {
        let existing = self
            .held
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(doc)
            .cloned();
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
                let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
                if held.get(doc).map(DocLeaseGrant::epoch) == Some(grant.epoch()) {
                    held.remove(doc);
                }
                Err(CellRouteError::Lease(LeaseRefusal::Fenced))
            }
            Err(other) => Err(other.into()),
        }
    }

    pub async fn renew_all(&self) -> (usize, Vec<DocId>) {
        let snapshot: Vec<(DocId, LeaseEpoch)> = self
            .held
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .map(|(doc, grant)| (doc.clone(), grant.epoch()))
            .collect();
        let now_ms = self.clock.now_ms();
        let mut renewed = 0usize;
        let mut evicted = Vec::new();
        for (doc, epoch) in snapshot {
            match self
                .leases
                .renew(&doc, &self.worker_id, epoch, now_ms, self.lease_ttl_ms)
                .await
            {
                Ok(grant) => {
                    let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
                    if held.get(&doc).map(DocLeaseGrant::epoch) == Some(epoch) {
                        held.insert(doc, grant);
                    }
                    renewed += 1;
                }
                Err(LeaseRefusal::Fenced) => {
                    let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
                    if held.get(&doc).map(DocLeaseGrant::epoch) == Some(epoch) {
                        held.remove(&doc);
                    }
                    evicted.push(doc);
                }
                Err(_) => {}
            }
        }
        (renewed, evicted)
    }

    pub async fn drain(&self) -> usize {
        let drained: Vec<(DocId, LeaseEpoch)> = {
            let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
            held.drain()
                .map(|(doc, grant)| (doc, grant.epoch()))
                .collect()
        };
        let mut released = 0usize;
        for (doc, epoch) in drained {
            if self
                .leases
                .release(&doc, &self.worker_id, epoch)
                .await
                .is_ok()
            {
                released += 1;
            }
        }
        released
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
