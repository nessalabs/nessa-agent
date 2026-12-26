use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth_core::OrganizationId;
use nessa_data::{params, SqlError, SqlSchema, SqlStore};
use serde::{Deserialize, Serialize};
use tokio::sync::{Mutex, Semaphore};

use super::records::{seal, unseal};
use crate::application::team_connectors::ConnectorId;
use crate::application::team_credentials::{
    ConnectorCredentials, Outbox, QueuedRevocation, RequestMemo, Revocation, SecretApplied,
    SecretRevision, TeamAuditRecord, TeamCredentialAudit, TokenHint,
};
use crate::application::{AuditFailure, RecordFailure, TokenMaterial};
use crate::domain::{ConnectorGrant, ConnectorRow, CredentialState, RefreshClaim};

enum Written {
    Sql(SqlError),
    Released,
    Repeated(bool),
}

impl From<SqlError> for Written {
    fn from(error: SqlError) -> Self {
        Self::Sql(error)
    }
}

const REQUEST_KEPT_MS: u64 = 24 * 60 * 60 * 1000;

pub const SCHEMA: SqlSchema = SqlSchema {
    name: "connector_credentials",
    sqlite: "PRAGMA user_version = 1;
CREATE TABLE credentials(
    organization TEXT NOT NULL,
    connector TEXT NOT NULL,
    revision INTEGER NOT NULL CHECK(revision > 0),
    sealed BLOB NOT NULL,
    PRIMARY KEY(organization, connector));
CREATE TABLE revocations(
    id TEXT PRIMARY KEY,
    organization TEXT NOT NULL,
    connector TEXT NOT NULL,
    due_ms INTEGER NOT NULL,
    tries INTEGER NOT NULL,
    claimed INTEGER NOT NULL,
    version INTEGER NOT NULL,
    sealed BLOB NOT NULL);
CREATE INDEX revocations_due ON revocations(due_ms);
CREATE TABLE requests(
    key TEXT PRIMARY KEY,
    applied INTEGER NOT NULL,
    at_ms INTEGER NOT NULL);",
    postgres: "CREATE TABLE credentials(
    organization text NOT NULL,
    connector text NOT NULL,
    revision bigint NOT NULL CHECK(revision > 0),
    sealed bytea NOT NULL,
    PRIMARY KEY(organization, connector));
CREATE TABLE revocations(
    id text PRIMARY KEY,
    organization text NOT NULL,
    connector text NOT NULL,
    due_ms bigint NOT NULL,
    tries bigint NOT NULL,
    claimed bigint NOT NULL,
    version bigint NOT NULL,
    sealed bytea NOT NULL);
CREATE INDEX revocations_due ON revocations(due_ms);
CREATE TABLE requests(
    key text PRIMARY KEY,
    applied bigint NOT NULL,
    at_ms bigint NOT NULL);",
    steps: &[],
};

pub trait RowSeal: Send + Sync {
    fn seal(&self, plain: &[u8]) -> Result<Vec<u8>, RecordFailure>;
    fn unseal(&self, sealed: &[u8]) -> Result<Vec<u8>, RecordFailure>;
}

pub const ROW_KEY_BYTES: usize = 32;

pub struct KeySeal {
    key: zeroize::Zeroizing<Vec<u8>>,
}

impl KeySeal {
    pub fn new(key: &[u8]) -> Result<Self, RecordFailure> {
        if key.len() != ROW_KEY_BYTES {
            return Err(RecordFailure::Unavailable);
        }
        Ok(Self {
            key: zeroize::Zeroizing::new(key.to_vec()),
        })
    }
}

impl RowSeal for KeySeal {
    fn seal(&self, plain: &[u8]) -> Result<Vec<u8>, RecordFailure> {
        seal(&self.key, plain)
    }

    fn unseal(&self, sealed: &[u8]) -> Result<Vec<u8>, RecordFailure> {
        unseal(&self.key, sealed).ok_or(RecordFailure::Unavailable)
    }
}

#[derive(Clone)]
pub struct SqlConnectorCredentials {
    store: SqlStore,
    seal: Arc<dyn RowSeal>,
    blocking: Arc<Semaphore>,
}

impl SqlConnectorCredentials {
    pub fn new(store: SqlStore, seal: Arc<dyn RowSeal>) -> Self {
        Self {
            store,
            seal,
            blocking: Arc::new(Semaphore::new(4)),
        }
    }

    async fn run<T, F>(&self, work: F) -> Result<T, SqlError>
    where
        T: Send + 'static,
        F: FnOnce(&SqlStore) -> Result<T, SqlError> + Send + 'static,
    {
        let permit = self
            .blocking
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| SqlError::Invalid("closed".into()))?;
        let store = self.store.clone();
        nessa_telemetry::blocking(move || {
            let _permit = permit;
            work(&store)
        })
        .await
        .map_err(|error| SqlError::Invalid(error.to_string()))?
    }
}

#[async_trait]
impl ConnectorCredentials for SqlConnectorCredentials {
    fn epoch(&self) -> u64 {
        self.store.epoch().get()
    }

    async fn load(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
    ) -> Result<(SecretRevision, Option<ConnectorRow>), RecordFailure> {
        let (owner, id) = (
            organization.as_str().to_owned(),
            connector.as_str().to_owned(),
        );
        let found = self
            .run(move |store| {
                store.read(|tx| {
                    tx.query_opt(
                        "SELECT revision, sealed FROM credentials WHERE organization = ? AND connector = ?",
                        params![owner, id],
                    )?
                    .map(|row| Ok::<_, SqlError>((row.get::<u64>(0)?, row.get::<Vec<u8>>(1)?)))
                    .transpose()
                })
            })
            .await
            .map_err(|_| RecordFailure::Unavailable)?;
        match found {
            None => Ok((SecretRevision::ABSENT, None)),
            Some((revision, sealed)) if sealed.is_empty() => {
                Ok((SecretRevision::new(revision), None))
            }
            Some((revision, sealed)) => {
                let row = self
                    .seal
                    .unseal(&sealed)
                    .and_then(|plain| decode(organization, connector, &plain))
                    .unwrap_or_else(|_| {
                        tracing::warn!(
                            revision,
                            "a connector credential could not be opened; it needs consent again"
                        );
                        ConnectorRow::unreadable(revision)
                    });
                Ok((SecretRevision::new(revision), Some(row)))
            }
        }
    }

    async fn apply_with(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
        expected: SecretRevision,
        row: Option<ConnectorRow>,
        outbox: Outbox,
    ) -> Result<SecretApplied, RecordFailure> {
        let sealed = row
            .as_ref()
            .map(|row| self.seal.seal(&encode(organization, connector, row)?))
            .transpose()?;
        let queued = self.sealed_revocations(organization, connector, &outbox.revoke)?;
        let (organization, connector) = (
            organization.as_str().to_owned(),
            connector.as_str().to_owned(),
        );
        let (release, now_ms, request) = (outbox.release, outbox.now_ms, outbox.request);
        let answer = self
            .run(move |store| {
                let written = store.write(|tx| -> Result<SecretApplied, Written> {
                    let current = tx
                        .query_opt(
                            "SELECT revision FROM credentials WHERE organization = ? AND connector = ?",
                            params![organization, connector],
                        )?
                        .map(|row| row.get::<u64>(0))
                        .transpose()?
                        .unwrap_or(0);
                    if current != expected.get() {
                        return Ok(SecretApplied::Stale(SecretRevision::new(current)));
                    }
                    if let Some(request) = &request {
                        memo(tx, request, now_ms)?;
                    }
                    let next = current + 1;
                    let sealed = sealed.unwrap_or_default();
                    let written = if current == 0 {
                        tx.execute(
                            "INSERT INTO credentials(organization, connector, revision, sealed) VALUES (?, ?, ?, ?)
                             ON CONFLICT(organization, connector) DO NOTHING",
                            params![organization, connector, next, sealed],
                        )?
                    } else {
                        tx.execute(
                            "UPDATE credentials SET revision = ?, sealed = ? WHERE organization = ? AND connector = ? AND revision = ?",
                            params![next, sealed, organization, connector, current],
                        )?
                    };
                    if written != 1 {
                        return Ok(SecretApplied::Stale(SecretRevision::new(current)));
                    }
                    for id in &release {
                        let released = tx.execute(
                            "DELETE FROM revocations WHERE id = ? AND organization = ? AND connector = ? AND claimed = 0 AND due_ms > ?",
                            params![id, organization, connector, now_ms],
                        )?;
                        if released != 1 {
                            return Err(Written::Released);
                        }
                    }
                    for (id, sealed) in &queued {
                        insert_revocation(tx, id, &organization, &connector, now_ms, sealed)?;
                    }
                    Ok(SecretApplied::Applied(SecretRevision::new(next)))
                });
                match written {
                    Ok(applied) => Ok(applied),
                    Err(Written::Released) => Ok(SecretApplied::Released),
                    Err(Written::Repeated(applied)) => Ok(SecretApplied::Repeated { applied }),
                    Err(Written::Sql(error)) => Err(error),
                }
            })
            .await;
        match answer {
            Ok(applied) => Ok(applied),
            Err(SqlError::Deposed) => Ok(SecretApplied::Deposed),
            Err(_) => Err(RecordFailure::Unavailable),
        }
    }

    async fn park(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
        revocations: Vec<Revocation>,
        due_ms: u64,
    ) -> Result<(), RecordFailure> {
        let queued = self.sealed_revocations(organization, connector, &revocations)?;
        let (organization, connector) = (
            organization.as_str().to_owned(),
            connector.as_str().to_owned(),
        );
        self.run(move |store| {
            store.write(|tx| {
                for (id, sealed) in &queued {
                    insert_revocation(tx, id, &organization, &connector, due_ms, sealed)?;
                }
                Ok::<_, SqlError>(())
            })
        })
        .await
        .map_err(|_| RecordFailure::Unavailable)
    }

    async fn take(
        &self,
        now_ms: u64,
        limit: usize,
        claim_ms: u64,
    ) -> Result<Vec<QueuedRevocation>, RecordFailure> {
        let until = now_ms.saturating_add(claim_ms);
        let rows = self
            .run(move |store| {
                store.write(|tx| {
                    let rows = tx
                        .query(
                            "SELECT id, organization, connector, tries, sealed, version FROM revocations WHERE due_ms <= ? ORDER BY due_ms LIMIT ?",
                            params![now_ms, limit],
                        )?
                        .into_iter()
                        .map(|row| {
                            Ok::<_, SqlError>((
                                row.get::<String>(0)?,
                                row.get::<String>(1)?,
                                row.get::<String>(2)?,
                                row.get::<u64>(3)?,
                                row.get::<Vec<u8>>(4)?,
                                row.get::<u64>(5)?,
                            ))
                        })
                        .collect::<Result<Vec<_>, _>>()?;
                    let mut claimed = Vec::with_capacity(rows.len());
                    for row in rows {
                        let taken = tx.execute(
                            "UPDATE revocations SET claimed = 1, due_ms = ? WHERE id = ? AND version = ?",
                            params![until, row.0, row.5],
                        )?;
                        if taken == 1 {
                            claimed.push(row);
                        }
                    }
                    let rows = claimed;
                    Ok::<_, SqlError>(rows)
                })
            })
            .await
            .map_err(|_| RecordFailure::Unavailable)?;
        Ok(rows
            .into_iter()
            .map(|(id, organization, connector, tries, sealed, version)| {
                let revocation = self
                    .seal
                    .unseal(&sealed)
                    .and_then(|plain| decode_revocation(&id, &organization, &connector, &plain))
                    .ok();
                QueuedRevocation {
                    id,
                    version,
                    organization,
                    connector,
                    revocation,
                    tries: u32::try_from(tries).unwrap_or(u32::MAX),
                }
            })
            .collect())
    }

    async fn settle(
        &self,
        id: &str,
        version: u64,
        next_due_ms: Option<u64>,
    ) -> Result<(), RecordFailure> {
        let id = id.to_owned();
        self.run(move |store| {
            store.write(|tx| {
                match next_due_ms {
                    None => tx.execute(
                        "DELETE FROM revocations WHERE id = ? AND version = ?",
                        params![id, version],
                    )?,
                    Some(due) => tx.execute(
                        "UPDATE revocations SET due_ms = ?, tries = tries + 1 WHERE id = ? AND version = ?",
                        params![due, id, version],
                    )?,
                };
                Ok::<_, SqlError>(())
            })
        })
        .await
        .map_err(|_| RecordFailure::Unavailable)
    }

    async fn rows(&self) -> Result<Vec<(OrganizationId, ConnectorId)>, RecordFailure> {
        let rows = self
            .run(|store| {
                store.read(|tx| {
                    tx.query(
                        "SELECT organization, connector FROM credentials WHERE length(sealed) > 0",
                        params![],
                    )?
                    .into_iter()
                    .map(|row| Ok::<_, SqlError>((row.get::<String>(0)?, row.get::<String>(1)?)))
                    .collect::<Result<Vec<_>, _>>()
                })
            })
            .await
            .map_err(|_| RecordFailure::Unavailable)?;
        Ok(rows
            .into_iter()
            .filter_map(|(organization, connector)| {
                Some((
                    OrganizationId::new(organization).ok()?,
                    ConnectorId::new(connector)?,
                ))
            })
            .collect())
    }

    async fn remember(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
        expected: SecretRevision,
        request: RequestMemo,
        now_ms: u64,
    ) -> Result<SecretApplied, RecordFailure> {
        let (organization, connector) = (
            organization.as_str().to_owned(),
            connector.as_str().to_owned(),
        );
        let answer = self
            .run(move |store| {
                let written = store.write(|tx| -> Result<SecretApplied, Written> {
                    let current = tx
                        .query_opt(
                            "SELECT revision FROM credentials WHERE organization = ? AND connector = ?",
                            params![organization, connector],
                        )?
                        .map(|row| row.get::<u64>(0))
                        .transpose()?
                        .unwrap_or(0);
                    if current != expected.get() {
                        return Ok(SecretApplied::Stale(SecretRevision::new(current)));
                    }
                    memo(tx, &request, now_ms)?;
                    Ok(SecretApplied::Applied(expected))
                });
                match written {
                    Ok(applied) => Ok(applied),
                    Err(Written::Repeated(applied)) => Ok(SecretApplied::Repeated { applied }),
                    Err(Written::Released) => Ok(SecretApplied::Released),
                    Err(Written::Sql(error)) => Err(error),
                }
            })
            .await;
        match answer {
            Ok(applied) => Ok(applied),
            Err(SqlError::Deposed) => Ok(SecretApplied::Deposed),
            Err(_) => Err(RecordFailure::Unavailable),
        }
    }

    async fn requested(&self, request: &str) -> Result<Option<bool>, RecordFailure> {
        let request = request.to_owned();
        self.run(move |store| {
            store.read(|tx| {
                tx.query_opt(
                    "SELECT applied FROM requests WHERE key = ?",
                    params![request],
                )?
                .map(|row| Ok::<_, SqlError>(row.get::<u64>(0)? != 0))
                .transpose()
            })
        })
        .await
        .map_err(|_| RecordFailure::Unavailable)
    }
}

impl SqlConnectorCredentials {
    fn sealed_revocations(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
        revocations: &[Revocation],
    ) -> Result<Vec<(String, Vec<u8>)>, RecordFailure> {
        revocations
            .iter()
            .map(|revocation| {
                let plain = encode_revocation(organization, connector, revocation)?;
                Ok((revocation.id.clone(), self.seal.seal(&plain)?))
            })
            .collect()
    }
}

fn memo(tx: &mut dyn nessa_data::Tx, request: &RequestMemo, now_ms: u64) -> Result<(), Written> {
    tx.execute(
        "DELETE FROM requests WHERE at_ms < ?",
        params![now_ms.saturating_sub(REQUEST_KEPT_MS)],
    )?;
    let fresh = tx.execute(
        "INSERT INTO requests(key, applied, at_ms) VALUES (?, ?, ?) ON CONFLICT(key) DO NOTHING",
        params![request.key, u64::from(request.applied), now_ms],
    )?;
    if fresh == 1 {
        return Ok(());
    }
    let applied = tx
        .query_opt(
            "SELECT applied FROM requests WHERE key = ?",
            params![request.key],
        )?
        .map(|row| row.get::<u64>(0))
        .transpose()?
        .unwrap_or(1);
    Err(Written::Repeated(applied != 0))
}

fn insert_revocation(
    tx: &mut dyn nessa_data::Tx,
    id: &str,
    organization: &str,
    connector: &str,
    due_ms: u64,
    sealed: &[u8],
) -> Result<(), SqlError> {
    tx.execute(
        "INSERT INTO revocations(id, organization, connector, due_ms, tries, claimed, version, sealed) VALUES (?, ?, ?, ?, 0, 0, 0, ?)
         ON CONFLICT(id) DO UPDATE SET version = revocations.version + 1,
             due_ms = CASE WHEN revocations.claimed = 0 AND excluded.due_ms < revocations.due_ms THEN excluded.due_ms ELSE revocations.due_ms END",
        params![id, organization, connector, due_ms, sealed.to_vec()],
    )?;
    Ok(())
}

#[derive(Default)]
struct MemoryRows {
    fence: u64,
    rows: HashMap<(String, String), (u64, Option<ConnectorRow>)>,
    queue: HashMap<String, (QueuedRevocation, u64, bool)>,
    requests: HashMap<String, (bool, u64)>,
    applies: u64,
    failing: bool,
    parking_fails: bool,
}

#[derive(Clone)]
pub struct MemoryConnectorCredentials {
    shared: Arc<Mutex<MemoryRows>>,
    epoch: u64,
}

impl MemoryConnectorCredentials {
    pub fn new() -> Self {
        Self {
            shared: Arc::new(Mutex::new(MemoryRows {
                fence: 1,
                ..MemoryRows::default()
            })),
            epoch: 1,
        }
    }

    pub async fn at_epoch(&self, epoch: u64) -> Self {
        let mut shared = self.shared.lock().await;
        shared.fence = shared.fence.max(epoch);
        Self {
            shared: self.shared.clone(),
            epoch,
        }
    }

    pub async fn applies(&self) -> u64 {
        self.shared.lock().await.applies
    }

    pub async fn queued(&self) -> Vec<(QueuedRevocation, u64)> {
        let mut queued: Vec<_> = self
            .shared
            .lock()
            .await
            .queue
            .values()
            .map(|(queued, due, _)| (queued.clone(), *due))
            .collect();
        queued.sort_by(|a, b| a.0.id.cmp(&b.0.id));
        queued
    }

    pub async fn fail(&self, failing: bool) {
        self.shared.lock().await.failing = failing;
    }

    pub async fn fail_parking(&self, failing: bool) {
        self.shared.lock().await.parking_fails = failing;
    }
}

impl Default for MemoryConnectorCredentials {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl ConnectorCredentials for MemoryConnectorCredentials {
    fn epoch(&self) -> u64 {
        self.epoch
    }

    async fn load(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
    ) -> Result<(SecretRevision, Option<ConnectorRow>), RecordFailure> {
        let shared = self.shared.lock().await;
        if shared.failing {
            return Err(RecordFailure::Unavailable);
        }
        Ok(shared
            .rows
            .get(&memory_key(organization, connector))
            .map_or((SecretRevision::ABSENT, None), |(revision, row)| {
                (SecretRevision::new(*revision), row.clone())
            }))
    }

    async fn apply_with(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
        expected: SecretRevision,
        row: Option<ConnectorRow>,
        outbox: Outbox,
    ) -> Result<SecretApplied, RecordFailure> {
        let mut shared = self.shared.lock().await;
        if shared.failing {
            return Err(RecordFailure::Unavailable);
        }
        if shared.fence > self.epoch {
            return Ok(SecretApplied::Deposed);
        }
        let key = memory_key(organization, connector);
        let current = shared.rows.get(&key).map_or(0, |(revision, _)| *revision);
        if current != expected.get() {
            return Ok(SecretApplied::Stale(SecretRevision::new(current)));
        }
        let waiting = |id: &String| {
            shared.queue.get(id).is_some_and(|(queued, due, claimed)| {
                !claimed
                    && *due > outbox.now_ms
                    && queued.organization == key.0
                    && queued.connector == key.1
            })
        };
        if !outbox.release.iter().all(waiting) {
            return Ok(SecretApplied::Released);
        }
        if let Some(request) = &outbox.request {
            let floor = outbox.now_ms.saturating_sub(REQUEST_KEPT_MS);
            shared.requests.retain(|_, (_, at)| *at >= floor);
            if let Some((applied, _)) = shared.requests.get(&request.key) {
                return Ok(SecretApplied::Repeated { applied: *applied });
            }
            shared
                .requests
                .insert(request.key.clone(), (request.applied, outbox.now_ms));
        }
        for id in &outbox.release {
            shared.queue.remove(id);
        }
        for revocation in outbox.revoke {
            enqueue(&mut shared.queue, &key, revocation, outbox.now_ms);
        }
        shared.applies += 1;
        let next = current + 1;
        shared.rows.insert(key, (next, row));
        Ok(SecretApplied::Applied(SecretRevision::new(next)))
    }

    async fn park(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
        revocations: Vec<Revocation>,
        due_ms: u64,
    ) -> Result<(), RecordFailure> {
        let mut shared = self.shared.lock().await;
        if shared.failing || shared.parking_fails || shared.fence > self.epoch {
            return Err(RecordFailure::Unavailable);
        }
        let key = memory_key(organization, connector);
        for revocation in revocations {
            enqueue(&mut shared.queue, &key, revocation, due_ms);
        }
        Ok(())
    }

    async fn take(
        &self,
        now_ms: u64,
        limit: usize,
        claim_ms: u64,
    ) -> Result<Vec<QueuedRevocation>, RecordFailure> {
        let mut shared = self.shared.lock().await;
        if shared.failing {
            return Err(RecordFailure::Unavailable);
        }
        let mut due: Vec<(String, u64)> = shared
            .queue
            .iter()
            .filter(|(_, (_, due, _))| *due <= now_ms)
            .map(|(id, (_, due, _))| (id.clone(), *due))
            .collect();
        due.sort_by_key(|(_, due)| *due);
        let mut taken = Vec::new();
        for (id, _) in due.into_iter().take(limit) {
            if let Some((queued, due, claimed)) = shared.queue.get_mut(&id) {
                *claimed = true;
                *due = now_ms.saturating_add(claim_ms);
                taken.push(queued.clone());
            }
        }
        Ok(taken)
    }

    async fn settle(
        &self,
        id: &str,
        version: u64,
        next_due_ms: Option<u64>,
    ) -> Result<(), RecordFailure> {
        let mut shared = self.shared.lock().await;
        if shared.failing {
            return Err(RecordFailure::Unavailable);
        }
        if shared
            .queue
            .get(id)
            .is_none_or(|(queued, _, _)| queued.version != version)
        {
            return Ok(());
        }
        match next_due_ms {
            None => {
                shared.queue.remove(id);
            }
            Some(next) => {
                if let Some((queued, due, _)) = shared.queue.get_mut(id) {
                    queued.tries = queued.tries.saturating_add(1);
                    *due = next;
                }
            }
        }
        Ok(())
    }

    async fn rows(&self) -> Result<Vec<(OrganizationId, ConnectorId)>, RecordFailure> {
        let shared = self.shared.lock().await;
        if shared.failing {
            return Err(RecordFailure::Unavailable);
        }
        Ok(shared
            .rows
            .iter()
            .filter(|(_, (_, row))| row.is_some())
            .filter_map(|((organization, connector), _)| {
                Some((
                    OrganizationId::new(organization.clone()).ok()?,
                    ConnectorId::new(connector.clone())?,
                ))
            })
            .collect())
    }

    async fn remember(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
        expected: SecretRevision,
        request: RequestMemo,
        now_ms: u64,
    ) -> Result<SecretApplied, RecordFailure> {
        let mut shared = self.shared.lock().await;
        if shared.failing {
            return Err(RecordFailure::Unavailable);
        }
        if shared.fence > self.epoch {
            return Ok(SecretApplied::Deposed);
        }
        let current = shared
            .rows
            .get(&memory_key(organization, connector))
            .map_or(0, |(revision, _)| *revision);
        if current != expected.get() {
            return Ok(SecretApplied::Stale(SecretRevision::new(current)));
        }
        let floor = now_ms.saturating_sub(REQUEST_KEPT_MS);
        shared.requests.retain(|_, (_, at)| *at >= floor);
        if let Some((applied, _)) = shared.requests.get(&request.key) {
            return Ok(SecretApplied::Repeated { applied: *applied });
        }
        shared
            .requests
            .insert(request.key, (request.applied, now_ms));
        Ok(SecretApplied::Applied(expected))
    }

    async fn requested(&self, request: &str) -> Result<Option<bool>, RecordFailure> {
        let shared = self.shared.lock().await;
        if shared.failing {
            return Err(RecordFailure::Unavailable);
        }
        Ok(shared.requests.get(request).map(|(applied, _)| *applied))
    }
}

fn enqueue(
    queue: &mut HashMap<String, (QueuedRevocation, u64, bool)>,
    key: &(String, String),
    revocation: Revocation,
    due_ms: u64,
) {
    let id = revocation.id.clone();
    if let Some((queued, due, claimed)) = queue.get_mut(&id) {
        queued.version += 1;
        if !*claimed {
            *due = (*due).min(due_ms);
        }
        return;
    }
    queue.insert(
        id.clone(),
        (
            QueuedRevocation {
                id,
                version: 0,
                organization: key.0.clone(),
                connector: key.1.clone(),
                revocation: Some(revocation),
                tries: 0,
            },
            due_ms,
            false,
        ),
    );
}

fn memory_key(organization: &OrganizationId, connector: &ConnectorId) -> (String, String) {
    (
        organization.as_str().to_owned(),
        connector.as_str().to_owned(),
    )
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredGrant {
    resource: String,
    issuer: String,
    token_endpoint: String,
    revocation_endpoint: Option<String>,
    client_id: String,
    account: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredMaterial {
    access: String,
    refresh: Option<String>,
    generation: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredClaim {
    epoch: u64,
    generation: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredRow {
    organization: String,
    connector: String,
    grant: Option<StoredGrant>,
    material: Option<StoredMaterial>,
    expires_at_ms: Option<u64>,
    claim: Option<StoredClaim>,
    state: String,
    floor: u64,
}

fn encode(
    organization: &OrganizationId,
    connector: &ConnectorId,
    row: &ConnectorRow,
) -> Result<Vec<u8>, RecordFailure> {
    let stored = StoredRow {
        organization: organization.as_str().to_owned(),
        connector: connector.as_str().to_owned(),
        grant: row.grant.as_ref().map(|grant| StoredGrant {
            resource: grant.resource.clone(),
            issuer: grant.issuer.clone(),
            token_endpoint: grant.token_endpoint.clone(),
            revocation_endpoint: grant.revocation_endpoint.clone(),
            client_id: grant.client_id.clone(),
            account: grant.account.clone(),
        }),
        material: row.material.as_ref().map(|material| StoredMaterial {
            access: material.access_token.clone(),
            refresh: material.refresh_token.clone(),
            generation: material.generation,
        }),
        expires_at_ms: row.expires_at_ms,
        claim: row.claim.map(|claim| StoredClaim {
            epoch: claim.epoch,
            generation: claim.generation,
        }),
        state: match row.state {
            CredentialState::Ready => "ready",
            CredentialState::NeedsConsent => "needs_consent",
            CredentialState::NotRequired => "not_required",
        }
        .to_owned(),
        floor: row.floor,
    };
    serde_json::to_vec(&stored).map_err(|_| RecordFailure::Unavailable)
}

fn decode(
    organization: &OrganizationId,
    connector: &ConnectorId,
    plain: &[u8],
) -> Result<ConnectorRow, RecordFailure> {
    let stored: StoredRow =
        serde_json::from_slice(plain).map_err(|_| RecordFailure::Unavailable)?;
    if stored.organization != organization.as_str() || stored.connector != connector.as_str() {
        return Err(RecordFailure::Unavailable);
    }
    Ok(ConnectorRow {
        grant: stored.grant.map(|grant| ConnectorGrant {
            resource: grant.resource,
            issuer: grant.issuer,
            token_endpoint: grant.token_endpoint,
            revocation_endpoint: grant.revocation_endpoint,
            client_id: grant.client_id,
            account: grant.account,
        }),
        material: stored.material.map(|material| TokenMaterial {
            access_token: material.access,
            refresh_token: material.refresh,
            generation: material.generation,
        }),
        expires_at_ms: stored.expires_at_ms,
        claim: stored.claim.map(|claim| RefreshClaim {
            epoch: claim.epoch,
            generation: claim.generation,
        }),
        state: match stored.state.as_str() {
            "ready" => CredentialState::Ready,
            "needs_consent" => CredentialState::NeedsConsent,
            "not_required" => CredentialState::NotRequired,
            _ => return Err(RecordFailure::Unavailable),
        },
        floor: stored.floor,
    })
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredRevocation {
    id: String,
    organization: String,
    connector: String,
    endpoint: Option<String>,
    client_id: String,
    issuer: String,
    token: String,
    hint: String,
}

fn encode_revocation(
    organization: &OrganizationId,
    connector: &ConnectorId,
    revocation: &Revocation,
) -> Result<Vec<u8>, RecordFailure> {
    serde_json::to_vec(&StoredRevocation {
        id: revocation.id.clone(),
        organization: organization.as_str().to_owned(),
        connector: connector.as_str().to_owned(),
        endpoint: revocation.endpoint.clone(),
        client_id: revocation.client_id.clone(),
        issuer: revocation.issuer.clone(),
        token: revocation.token.clone(),
        hint: revocation.hint.as_str().to_owned(),
    })
    .map_err(|_| RecordFailure::Unavailable)
}

fn decode_revocation(
    id: &str,
    organization: &str,
    connector: &str,
    plain: &[u8],
) -> Result<Revocation, RecordFailure> {
    let stored: StoredRevocation =
        serde_json::from_slice(plain).map_err(|_| RecordFailure::Unavailable)?;
    if stored.id != id || stored.organization != organization || stored.connector != connector {
        return Err(RecordFailure::Unavailable);
    }
    Ok(Revocation {
        id: stored.id,
        endpoint: stored.endpoint,
        client_id: stored.client_id,
        issuer: stored.issuer,
        token: stored.token,
        hint: match stored.hint.as_str() {
            "access_token" => TokenHint::Access,
            "refresh_token" => TokenHint::Refresh,
            _ => return Err(RecordFailure::Unavailable),
        },
    })
}

#[derive(Clone, Default)]
pub struct MemoryTeamAudit {
    records: Arc<std::sync::Mutex<Vec<TeamAuditRecord>>>,
    failing: Arc<std::sync::atomic::AtomicBool>,
    failing_outcomes: Arc<std::sync::atomic::AtomicBool>,
}

impl MemoryTeamAudit {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn records(&self) -> Vec<TeamAuditRecord> {
        self.records
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    pub fn fail(&self, failing: bool) {
        self.failing
            .store(failing, std::sync::atomic::Ordering::SeqCst);
    }

    pub fn fail_outcomes(&self, failing: bool) {
        self.failing_outcomes
            .store(failing, std::sync::atomic::Ordering::SeqCst);
    }
}

#[async_trait]
impl TeamCredentialAudit for MemoryTeamAudit {
    async fn record_team(&self, record: &TeamAuditRecord) -> Result<(), AuditFailure> {
        if self.failing.load(std::sync::atomic::Ordering::SeqCst)
            || (!record.intent
                && self
                    .failing_outcomes
                    .load(std::sync::atomic::Ordering::SeqCst))
        {
            return Err(AuditFailure);
        }
        self.records
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(record.clone());
        Ok(())
    }
}

#[cfg(test)]
mod binding_tests {
    use super::{decode, encode};
    use crate::application::team_connectors::ConnectorId;
    use crate::domain::ConnectorRow;
    use nessa_auth_core::OrganizationId;

    #[test]
    fn a_row_opens_only_for_its_own_connector() {
        let organization = OrganizationId::new("org-1").unwrap();
        let other = OrganizationId::new("org-2").unwrap();
        let connector = ConnectorId::new("cn_aaaaaaaaaa").unwrap();
        let elsewhere = ConnectorId::new("cn_bbbbbbbbbb").unwrap();
        let row = ConnectorRow::not_required(None);
        let plain = encode(&organization, &connector, &row).unwrap();
        assert_eq!(decode(&organization, &connector, &plain).unwrap(), row);
        assert!(decode(&organization, &elsewhere, &plain).is_err());
        assert!(decode(&other, &connector, &plain).is_err());
    }
}
