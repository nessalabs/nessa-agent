//! Provider-neutral credential lifecycle commands.

use super::{
    dto::{
        CredentialGrantDto, CredentialMetadataDto, CredentialTransitionDto, MembershipInputDto,
        PrincipalInputDto,
    },
    ports::{AccessError, CredentialEvidence, PortFuture},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CredentialListing {
    pub credentials: Vec<CredentialMetadataDto>,
    pub outdated: BTreeSet<String>,
}

/// Composition selects the issuing use case; this is not a policy decision.
/// Offline provisioning and recovery have separate entry points.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CredentialIssuePurpose {
    Product,
    Webhook,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
/// Request to issue one exact credential, with retry identity separate from its secret.
pub struct IssueCredentialRequest {
    /// Server-selected use case whose restrictions the grant-policy owner applies.
    pub purpose: CredentialIssuePurpose,
    /// Caller-generated idempotency key scoped to `issuer_principal_id`.
    pub request_id: String,
    /// Verified issuing principal used to scope the idempotency receipt.
    pub issuer_principal_id: String,
    /// Server-selected stable credential identifier.
    pub credential_id: String,
    /// Existing or newly proposed non-admin principal.
    pub principal: PrincipalInputDto,
    /// Active member relationship for the same principal and organization.
    pub membership: MembershipInputDto,
    /// Server-selected deployment audience.
    pub audience_id: String,
    /// Inclusive issuance time in Unix seconds.
    pub issued_at: u64,
    /// Caller-requested exclusive expiry in Unix seconds.
    pub expires_at: Option<u64>,
    /// Exact action and resource restrictions requested by the caller.
    pub grants: Vec<CredentialGrantDto>,
}

/// The evidence variant is returned exactly once and cannot be serialized.
/// Every variant carries the committed lifecycle transitions of the command, so
/// a caller never observes success without the audit evidence that went with it.
pub enum IssueCredentialOutcome {
    /// Newly committed credential and its sole secret delivery.
    Issued {
        /// Public, secret-free credential metadata.
        metadata: CredentialMetadataDto,
        /// One-time bearer evidence; this value is never persisted as plaintext.
        evidence: CredentialEvidence,
        /// The issuance and any automatic supersessions committed with it.
        transitions: Vec<CredentialTransitionDto>,
    },
    /// A matching command was already committed and its secret cannot be replayed.
    ExistingSecretUnavailable {
        /// Public metadata for explicit revoke-and-reissue recovery.
        metadata: CredentialMetadataDto,
        /// The transitions the original command committed, unchanged.
        transitions: Vec<CredentialTransitionDto>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// Query public credentials owned by one verified organization.
pub struct ListCredentialsRequest {
    /// Organization whose metadata may be listed after caller authorization.
    pub organization_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// Idempotently revoke one exact credential after caller authorization.
pub struct RevokeCredentialRequest {
    /// Caller-generated idempotency key scoped to `issuer_principal_id`.
    pub request_id: String,
    /// Verified principal requesting revocation.
    pub issuer_principal_id: String,
    /// Exact credential to revoke.
    pub credential_id: String,
    /// Revocation time in Unix seconds.
    pub revoked_at: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// A committed revocation together with its evidence. A replayed or repeated
/// revocation returns the original record; a credential is revoked once.
pub struct RevokeCredentialOutcome {
    /// Registry revision after this command.
    pub revision: u64,
    /// The one revocation transition recorded for this credential.
    pub revocation: CredentialTransitionDto,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// Query committed lifecycle transitions of credentials owned by one organization.
pub struct ListTransitionsRequest {
    /// Organization whose credential transitions may be listed after caller authorization.
    pub organization_id: String,
}

/// Lifecycle failures distinguish rejected commands from unavailable storage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CredentialAdminError {
    /// Request identity or payload conflicts with existing state; do not retry unchanged.
    Conflict,
    /// A configured resource limit prevents this command.
    Capacity,
    /// The requested credential does not exist.
    NotFound,
    /// A matching webhook command has an ambiguous historical issuance origin.
    /// Preserve its evidence and revoke/reissue instead of retrying unchanged.
    OriginRecoveryRequired,
    /// The authority could not read or durably commit its state.
    Unavailable,
    NameRequired,
}
impl std::fmt::Display for CredentialAdminError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{self:?}")
    }
}
impl std::error::Error for CredentialAdminError {}

/// Managed-credential operations remain separate from credential verification.
pub trait CredentialAdmin: Send + Sync {
    /// Commit issuance before returning a one-time secret.
    fn issue<'a>(
        &'a self,
        request: IssueCredentialRequest,
    ) -> PortFuture<'a, IssueCredentialOutcome, CredentialAdminError>;
    /// Return secret-free metadata for the requested organization.
    fn list<'a>(
        &'a self,
        request: ListCredentialsRequest,
    ) -> PortFuture<'a, CredentialListing, CredentialAdminError>;
    /// Commit an idempotent revocation and return its evidence with the registry revision.
    fn revoke<'a>(
        &'a self,
        request: RevokeCredentialRequest,
    ) -> PortFuture<'a, RevokeCredentialOutcome, CredentialAdminError>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IssueWindowRequest {
    pub credential_id: String,
    pub minter_credential_id: String,
    pub lifetime_seconds: Option<u64>,
}

pub trait WindowCredentials: Send + Sync {
    fn issue_window<'a>(
        &'a self,
        request: IssueWindowRequest,
    ) -> PortFuture<'a, IssueCredentialOutcome, CredentialAdminError>;
}

/// Application-owned read side of credential audit evidence. The adapter that
/// commits a transition is the one that answers for it; nothing is reconstructed.
pub trait CredentialTransitionReader: Send + Sync {
    /// Return every committed transition of the organization's credentials, in
    /// commit order.
    fn list_transitions<'a>(
        &'a self,
        request: ListTransitionsRequest,
    ) -> PortFuture<'a, Vec<CredentialTransitionDto>, CredentialAdminError>;
}

/// Read the current committed authorization revision without exposing storage.
pub trait AuthRevisionSource: Send + Sync {
    /// Return the latest committed registry revision.
    fn revision(&self) -> Result<u64, AccessError>;
    /// Subscribe to committed revisions. Receivers may coalesce by reading the
    /// latest revision after any notification.
    fn subscribe(&self) -> Result<std::sync::mpsc::Receiver<u64>, AccessError>;
}

impl From<super::credential_registry::LocalStoreError> for CredentialAdminError {
    fn from(error: super::credential_registry::LocalStoreError) -> Self {
        use super::credential_registry::LocalStoreError;
        match error {
            LocalStoreError::Conflict => Self::Conflict,
            LocalStoreError::Capacity => Self::Capacity,
            LocalStoreError::NotFound => Self::NotFound,
            LocalStoreError::OriginRecoveryRequired => Self::OriginRecoveryRequired,
            LocalStoreError::NameRequired => Self::NameRequired,
            LocalStoreError::PersonLinksUnavailable
            | LocalStoreError::Locked
            | LocalStoreError::Deposed
            | LocalStoreError::NotInitialized
            | LocalStoreError::AlreadyInitialized
            | LocalStoreError::Corrupt
            | LocalStoreError::InvalidRegistry { .. }
            | LocalStoreError::Io(_) => Self::Unavailable,
        }
    }
}
