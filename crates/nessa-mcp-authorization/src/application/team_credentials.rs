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
    Deposed,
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
    ) -> Result<SecretApplied, RecordFailure>;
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
