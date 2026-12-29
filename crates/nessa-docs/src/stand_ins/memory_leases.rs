use crate::{
    application::DocLeases,
    domain::{lease_expiry, DocId, DocLeaseGrant, LeaseEpoch, LeaseRefusal, WorkerId},
};
use async_trait::async_trait;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

#[derive(Clone, Debug)]
struct LeaseRow {
    owner: WorkerId,
    epoch: LeaseEpoch,
    expires_at_ms: u64,
}

#[derive(Clone, Default)]
pub struct MemoryDocLeases {
    rows: Arc<Mutex<HashMap<DocId, LeaseRow>>>,
}

impl MemoryDocLeases {
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl DocLeases for MemoryDocLeases {
    async fn acquire(
        &self,
        doc: &DocId,
        worker: &WorkerId,
        now_ms: u64,
        ttl_ms: u64,
    ) -> Result<DocLeaseGrant, LeaseRefusal> {
        let expires_at_ms = lease_expiry(now_ms, ttl_ms)?;
        let mut rows = self
            .rows
            .lock()
            .map_err(|_| LeaseRefusal::Unavailable("lease mutex poisoned".into()))?;
        let next_epoch = match rows.get(doc) {
            Some(existing) if existing.owner != *worker && existing.expires_at_ms > now_ms => {
                return Err(LeaseRefusal::HeldByOther {
                    owner: existing.owner.clone(),
                    expires_at_ms: existing.expires_at_ms,
                });
            }
            Some(existing) => existing
                .epoch
                .next()
                .ok_or_else(|| LeaseRefusal::Unavailable("lease epoch overflow".into()))?,
            None => LeaseEpoch::FIRST,
        };
        rows.insert(
            doc.clone(),
            LeaseRow {
                owner: worker.clone(),
                epoch: next_epoch,
                expires_at_ms,
            },
        );
        Ok(DocLeaseGrant::new(
            doc.clone(),
            worker.clone(),
            next_epoch,
            expires_at_ms,
        ))
    }

    async fn renew(
        &self,
        doc: &DocId,
        worker: &WorkerId,
        epoch: LeaseEpoch,
        now_ms: u64,
        ttl_ms: u64,
    ) -> Result<DocLeaseGrant, LeaseRefusal> {
        let expires_at_ms = lease_expiry(now_ms, ttl_ms)?;
        let mut rows = self
            .rows
            .lock()
            .map_err(|_| LeaseRefusal::Unavailable("lease mutex poisoned".into()))?;
        let Some(existing) = rows.get_mut(doc) else {
            return Err(LeaseRefusal::Fenced);
        };
        if existing.owner != *worker || existing.epoch != epoch || existing.expires_at_ms <= now_ms
        {
            return Err(LeaseRefusal::Fenced);
        }
        existing.expires_at_ms = expires_at_ms;
        Ok(DocLeaseGrant::new(
            doc.clone(),
            worker.clone(),
            epoch,
            expires_at_ms,
        ))
    }

    async fn release(
        &self,
        doc: &DocId,
        worker: &WorkerId,
        epoch: LeaseEpoch,
    ) -> Result<(), LeaseRefusal> {
        let mut rows = self
            .rows
            .lock()
            .map_err(|_| LeaseRefusal::Unavailable("lease mutex poisoned".into()))?;
        let Some(existing) = rows.get_mut(doc) else {
            return Err(LeaseRefusal::Fenced);
        };
        if existing.owner != *worker || existing.epoch != epoch || existing.expires_at_ms == 0 {
            return Err(LeaseRefusal::Fenced);
        }
        existing.expires_at_ms = 0;
        Ok(())
    }

    async fn verify(
        &self,
        doc: &DocId,
        worker: &WorkerId,
        epoch: LeaseEpoch,
        now_ms: u64,
    ) -> Result<(), LeaseRefusal> {
        let rows = self
            .rows
            .lock()
            .map_err(|_| LeaseRefusal::Unavailable("lease mutex poisoned".into()))?;
        let Some(existing) = rows.get(doc) else {
            return Err(LeaseRefusal::Fenced);
        };
        if existing.owner != *worker || existing.epoch != epoch || existing.expires_at_ms <= now_ms
        {
            return Err(LeaseRefusal::Fenced);
        }
        Ok(())
    }
}
