use async_trait::async_trait;

use super::ports::{AuditFailure, RecordFailure};
use super::team_connectors::ConnectorId;
use crate::domain::ConnectorRow;
use nessa_auth::domain::OrganizationId;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct SecretRevision(u64);

impl SecretRevision {
    pub const ABSENT: Self = Self(0);

    pub fn new(value: u64) -> Self {
        Self(value)
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SecretApplied {
    Applied(SecretRevision),
    Stale(SecretRevision),
    Released,
    Repeated { applied: bool },
    Deposed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TokenHint {
    Access,
    Refresh,
}

impl TokenHint {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Access => "access_token",
            Self::Refresh => "refresh_token",
        }
    }
}

#[derive(Clone, Eq, PartialEq)]
pub struct Revocation {
    pub id: String,
    pub endpoint: Option<String>,
    pub client_id: String,
    pub issuer: String,
    pub token: String,
    pub hint: TokenHint,
}

impl std::fmt::Debug for Revocation {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Revocation")
            .field("id", &self.id)
            .field("issuer", &self.issuer)
            .field("hint", &self.hint)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QueuedRevocation {
    pub id: String,
    pub version: u64,
    pub organization: String,
    pub connector: String,
    pub revocation: Option<Revocation>,
    pub tries: u32,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Outbox {
    pub revoke: Vec<Revocation>,
    pub release: Vec<String>,
    pub now_ms: u64,
    pub request: Option<RequestMemo>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RequestMemo {
    pub key: String,
    pub applied: bool,
}

#[async_trait]
pub trait ConnectorCredentials: Send + Sync {
    fn epoch(&self) -> u64;

    async fn load(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
    ) -> Result<(SecretRevision, Option<ConnectorRow>), RecordFailure>;

    async fn apply(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
        expected: SecretRevision,
        row: Option<ConnectorRow>,
    ) -> Result<SecretApplied, RecordFailure> {
        self.apply_with(organization, connector, expected, row, Outbox::default())
            .await
    }

    async fn apply_with(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
        expected: SecretRevision,
        row: Option<ConnectorRow>,
        outbox: Outbox,
    ) -> Result<SecretApplied, RecordFailure>;

    async fn park(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
        revocations: Vec<Revocation>,
        due_ms: u64,
    ) -> Result<(), RecordFailure>;

    async fn take(
        &self,
        now_ms: u64,
        limit: usize,
        claim_ms: u64,
    ) -> Result<Vec<QueuedRevocation>, RecordFailure>;

    async fn settle(
        &self,
        id: &str,
        version: u64,
        next_due_ms: Option<u64>,
    ) -> Result<(), RecordFailure>;

    async fn rows(&self) -> Result<Vec<(OrganizationId, ConnectorId)>, RecordFailure>;

    async fn remember(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
        expected: SecretRevision,
        request: RequestMemo,
        now_ms: u64,
    ) -> Result<SecretApplied, RecordFailure>;

    async fn requested(&self, request: &str) -> Result<Option<bool>, RecordFailure>;
}

#[async_trait]
pub trait ConnectorPresence: Send + Sync {
    async fn present(
        &self,
        organization: &OrganizationId,
        connector: &ConnectorId,
    ) -> Result<bool, RecordFailure>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TeamAuditRecord {
    pub organization: String,
    pub connector: String,
    pub initiator: String,
    pub action: &'static str,
    pub intent: bool,
    pub generation: u64,
    pub outcome: &'static str,
}

#[async_trait]
pub trait TeamCredentialAudit: Send + Sync {
    async fn record_team(&self, record: &TeamAuditRecord) -> Result<(), AuditFailure>;
}
