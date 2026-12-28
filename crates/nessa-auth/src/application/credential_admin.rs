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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CredentialIssuePurpose {
    Product,
    Webhook,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct IssueCredentialRequest {
    pub purpose: CredentialIssuePurpose,
    pub request_id: String,
    pub issuer_principal_id: String,
    pub credential_id: String,
    pub principal: PrincipalInputDto,
    pub membership: MembershipInputDto,
    pub audience_id: String,
    pub issued_at: u64,
    pub expires_at: Option<u64>,
    pub grants: Vec<CredentialGrantDto>,
}

pub enum IssueCredentialOutcome {
    Issued {
        metadata: CredentialMetadataDto,
        evidence: CredentialEvidence,
        transitions: Vec<CredentialTransitionDto>,
    },
    ExistingSecretUnavailable {
        metadata: CredentialMetadataDto,
        transitions: Vec<CredentialTransitionDto>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListCredentialsRequest {
    pub organization_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RevokeCredentialRequest {
    pub request_id: String,
    pub issuer_principal_id: String,
    pub credential_id: String,
    pub revoked_at: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RevokeCredentialOutcome {
    pub revision: u64,
    pub revocation: CredentialTransitionDto,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListTransitionsRequest {
    pub organization_id: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CredentialAdminError {
    Conflict,
    Capacity,
    NotFound,
    OriginRecoveryRequired,
    Unavailable,
    NameRequired,
}
impl std::fmt::Display for CredentialAdminError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{self:?}")
    }
}
impl std::error::Error for CredentialAdminError {}

pub trait CredentialAdmin: Send + Sync {
    fn issue<'a>(
        &'a self,
        request: IssueCredentialRequest,
    ) -> PortFuture<'a, IssueCredentialOutcome, CredentialAdminError>;
    fn list<'a>(
        &'a self,
        request: ListCredentialsRequest,
    ) -> PortFuture<'a, CredentialListing, CredentialAdminError>;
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

pub trait CredentialTransitionReader: Send + Sync {
    fn list_transitions<'a>(
        &'a self,
        request: ListTransitionsRequest,
    ) -> PortFuture<'a, Vec<CredentialTransitionDto>, CredentialAdminError>;
}

pub trait AuthRevisionSource: Send + Sync {
    fn revision(&self) -> Result<u64, AccessError>;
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
