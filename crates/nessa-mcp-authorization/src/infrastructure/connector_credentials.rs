use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::domain::OrganizationId;
use nessa_sql::{params, SqlError, SqlSchema, SqlStore};
use serde::{Deserialize, Serialize};
use tokio::sync::{Mutex, Semaphore};

use super::records::{load_or_create_key, seal, unseal};
use crate::application::team_connectors::ConnectorId;
use crate::application::team_credentials::{
    ConnectorCredentials, SecretApplied, SecretRevision, TeamAuditRecord, TeamCredentialAudit,
};
use crate::application::{AuditFailure, RecordFailure, TokenMaterial};
use crate::domain::{ConnectorGrant, ConnectorRow, CredentialState, RefreshClaim};

pub const SCHEMA: SqlSchema = SqlSchema {
    name: "connector_credentials",
    sqlite: "PRAGMA user_version = 1;
CREATE TABLE credentials(
    organization TEXT NOT NULL,
    connector TEXT NOT NULL,
    revision INTEGER NOT NULL CHECK(revision > 0),
    sealed BLOB NOT NULL,
    PRIMARY KEY(organization, connector));",
    postgres: "CREATE TABLE credentials(
    organization text NOT NULL,
    connector text NOT NULL,
    revision bigint NOT NULL CHECK(revision > 0),
    sealed bytea NOT NULL,
    PRIMARY KEY(organization, connector));",
};

pub trait RowSeal: Send + Sync {
    fn seal(&self, plain: &[u8]) -> Result<Vec<u8>, RecordFailure>;
    fn unseal(&self, sealed: &[u8]) -> Result<Vec<u8>, RecordFailure>;
}

pub struct LocalKeySeal {
    key: Vec<u8>,
}

impl LocalKeySeal {
    pub fn open(directory: &Path) -> Result<Self, RecordFailure> {
        nessa_local_storage::create_directory(directory).map_err(|_| RecordFailure::Unavailable)?;
        Ok(Self {
            key: load_or_create_key(directory)?,
        })
    }
}

impl RowSeal for LocalKeySeal {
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
        tokio::task::spawn_blocking(move || {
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

    async fn apply(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
        expected: SecretRevision,
        row: Option<ConnectorRow>,
    ) -> Result<SecretApplied, RecordFailure> {
        let sealed = row
            .as_ref()
            .map(|row| self.seal.seal(&encode(organization, connector, row)?))
            .transpose()?;
        let (organization, connector) = (
            organization.as_str().to_owned(),
            connector.as_str().to_owned(),
        );
        let answer = self
            .run(move |store| {
                store.write(|tx| {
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
                    let next = current + 1;
                    tx.execute(
                        "INSERT INTO credentials(organization, connector, revision, sealed) VALUES (?, ?, ?, ?)
                         ON CONFLICT(organization, connector) DO UPDATE SET revision = excluded.revision, sealed = excluded.sealed",
                        params![organization, connector, next, sealed.unwrap_or_default()],
                    )?;
                    Ok(SecretApplied::Applied(SecretRevision::new(next)))
                })
            })
            .await;
        match answer {
            Ok(applied) => Ok(applied),
            Err(SqlError::Deposed) => Ok(SecretApplied::Deposed),
            Err(_) => Err(RecordFailure::Unavailable),
        }
    }
}

#[derive(Default)]
struct MemoryRows {
    fence: u64,
    rows: HashMap<(String, String), (u64, Option<ConnectorRow>)>,
    applies: u64,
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
        Ok(self
            .shared
            .lock()
            .await
            .rows
            .get(&memory_key(organization, connector))
            .map_or((SecretRevision::ABSENT, None), |(revision, row)| {
                (SecretRevision::new(*revision), row.clone())
            }))
    }

    async fn apply(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
        expected: SecretRevision,
        row: Option<ConnectorRow>,
    ) -> Result<SecretApplied, RecordFailure> {
        let mut shared = self.shared.lock().await;
        if shared.fence > self.epoch {
            return Ok(SecretApplied::Deposed);
        }
        let key = memory_key(organization, connector);
        let current = shared.rows.get(&key).map_or(0, |(revision, _)| *revision);
        if current != expected.get() {
            return Ok(SecretApplied::Stale(SecretRevision::new(current)));
        }
        shared.applies += 1;
        let next = current + 1;
        shared.rows.insert(key, (next, row));
        Ok(SecretApplied::Applied(SecretRevision::new(next)))
    }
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

#[derive(Clone, Default)]
pub struct MemoryTeamAudit {
    records: Arc<std::sync::Mutex<Vec<TeamAuditRecord>>>,
    failing: Arc<std::sync::atomic::AtomicBool>,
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
}

#[async_trait]
impl TeamCredentialAudit for MemoryTeamAudit {
    async fn record_team(&self, record: &TeamAuditRecord) -> Result<(), AuditFailure> {
        if self.failing.load(std::sync::atomic::Ordering::SeqCst) {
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
    use nessa_auth::domain::OrganizationId;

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
