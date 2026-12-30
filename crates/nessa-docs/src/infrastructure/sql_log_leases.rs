use super::SqlDocLog;
use crate::application::DocLeases;
use crate::domain::{lease_expiry, DocId, DocLeaseGrant, LeaseEpoch, LeaseRefusal, WorkerId};
use async_trait::async_trait;
use nessa_data::{params, SqlError, SqlStore};

struct LeaseFailure(LeaseRefusal);

impl From<SqlError> for LeaseFailure {
    fn from(error: SqlError) -> Self {
        Self(LeaseRefusal::Unavailable(error.to_string()))
    }
}

impl SqlDocLog {
    async fn run_lease<T: Send + 'static>(
        &self,
        work: impl FnOnce(&SqlStore) -> Result<T, LeaseFailure> + Send + 'static,
    ) -> Result<T, LeaseRefusal> {
        let permit = self
            .blocking
            .clone()
            .acquire_owned()
            .await
            .map_err(|error| LeaseRefusal::Unavailable(error.to_string()))?;
        let store = self.store.clone();
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            work(&store)
        })
        .await
        .map_err(|error| LeaseRefusal::Unavailable(error.to_string()))?
        .map_err(|LeaseFailure(error)| error)
    }
}

#[async_trait]
impl DocLeases for SqlDocLog {
    async fn acquire(
        &self,
        doc: &DocId,
        worker: &WorkerId,
        now_ms: u64,
        ttl_ms: u64,
    ) -> Result<DocLeaseGrant, LeaseRefusal> {
        let expires_at_ms = lease_expiry(now_ms, ttl_ms)?;
        let doc_id = doc.clone();
        let doc_str = doc.to_string();
        let worker_id = worker.clone();
        let worker_str = worker.as_str().to_owned();
        let epoch = self
            .run_lease(move |store| {
                store.write(|tx| {
                    let row = tx.query_opt(
                        "INSERT INTO doc_leases(doc, owner_worker, epoch, expires_at_ms)
                         VALUES (?, ?, 1, ?)
                         ON CONFLICT(doc) DO UPDATE SET
                             owner_worker = excluded.owner_worker,
                             epoch = doc_leases.epoch + 1,
                             expires_at_ms = excluded.expires_at_ms
                         WHERE doc_leases.owner_worker = excluded.owner_worker
                            OR doc_leases.expires_at_ms <= ?
                         RETURNING epoch",
                        params![doc_str, worker_str, expires_at_ms, now_ms],
                    )?;
                    if let Some(row) = row {
                        let raw: u64 = row.get(0)?;
                        return LeaseEpoch::new(raw).ok_or_else(|| {
                            LeaseFailure(LeaseRefusal::Unavailable(
                                "stored lease epoch is zero".into(),
                            ))
                        });
                    }
                    let holder = tx.query_opt(
                        "SELECT owner_worker, expires_at_ms FROM doc_leases WHERE doc = ?",
                        params![doc_str],
                    )?;
                    let Some(holder) = holder else {
                        return Err(LeaseFailure(LeaseRefusal::Unavailable(
                            "lease disappeared during acquire".into(),
                        )));
                    };
                    let owner_raw: String = holder.get(0)?;
                    let owner = WorkerId::new(&owner_raw).map_err(|error| {
                        LeaseFailure(LeaseRefusal::Unavailable(error.to_string()))
                    })?;
                    let held_until: u64 = holder.get(1)?;
                    Err(LeaseFailure(LeaseRefusal::HeldByOther {
                        owner,
                        expires_at_ms: held_until,
                    }))
                })
            })
            .await?;
        Ok(DocLeaseGrant::new(doc_id, worker_id, epoch, expires_at_ms))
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
        let doc_id = doc.clone();
        let doc_str = doc.to_string();
        let worker_id = worker.clone();
        let worker_str = worker.as_str().to_owned();
        let epoch_raw = epoch.get();
        self.run_lease(move |store| {
            store.write(|tx| {
                let updated = tx.execute(
                    "UPDATE doc_leases SET expires_at_ms = ?
                     WHERE doc = ? AND owner_worker = ? AND epoch = ? AND expires_at_ms > ?",
                    params![expires_at_ms, doc_str, worker_str, epoch_raw, now_ms],
                )?;
                if updated == 1 {
                    Ok(())
                } else {
                    Err(LeaseFailure(LeaseRefusal::Fenced))
                }
            })
        })
        .await?;
        Ok(DocLeaseGrant::new(doc_id, worker_id, epoch, expires_at_ms))
    }

    async fn release(
        &self,
        doc: &DocId,
        worker: &WorkerId,
        epoch: LeaseEpoch,
    ) -> Result<(), LeaseRefusal> {
        let doc_str = doc.to_string();
        let worker_str = worker.as_str().to_owned();
        let epoch_raw = epoch.get();
        self.run_lease(move |store| {
            store.write(|tx| {
                let updated = tx.execute(
                    "UPDATE doc_leases SET expires_at_ms = 0
                     WHERE doc = ? AND owner_worker = ? AND epoch = ? AND expires_at_ms > 0",
                    params![doc_str, worker_str, epoch_raw],
                )?;
                if updated == 1 {
                    Ok(())
                } else {
                    Err(LeaseFailure(LeaseRefusal::Fenced))
                }
            })
        })
        .await
    }

    async fn verify(
        &self,
        doc: &DocId,
        worker: &WorkerId,
        epoch: LeaseEpoch,
        now_ms: u64,
    ) -> Result<(), LeaseRefusal> {
        let doc_str = doc.to_string();
        let worker_str = worker.as_str().to_owned();
        let epoch_raw = epoch.get();
        self.run_lease(move |store| {
            store.read(|tx| {
                let active = tx.query_opt(
                    "SELECT 1 FROM doc_leases
                     WHERE doc = ? AND owner_worker = ? AND epoch = ? AND expires_at_ms > ?",
                    params![doc_str, worker_str, epoch_raw, now_ms],
                )?;
                if active.is_some() {
                    Ok(())
                } else {
                    Err(LeaseFailure(LeaseRefusal::Fenced))
                }
            })
        })
        .await
    }
}
