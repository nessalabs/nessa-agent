use super::{KnownWords, LocalStoreError, Registry, SignInStore, PANEL_PRINCIPAL};
use nessa_auth::application::{
    credential_admin::{CredentialIssuePurpose, IssueCredentialOutcome, IssueCredentialRequest},
    dto::{
        CredentialGrantDto, CredentialMetadataDto, IssuanceCauseDto, MembershipInputDto,
        TransitionCauseDto,
    },
    ports::{Clock, IssuePath},
};
use std::collections::HashSet;

pub(super) const WINDOW_LIMIT: usize = 32;
pub(super) const RESERVED_ROOM: usize = 16;

pub(super) struct WindowCommit<'a> {
    pub(super) minter_credential_id: &'a str,
    pub(super) clock: &'a dyn Clock,
    pub(super) lifetime_seconds: Option<u64>,
}

pub(super) fn window_credential_ids(registry: &Registry) -> HashSet<String> {
    issued_for(registry, &[IssuanceCauseDto::WindowIssue])
}

pub(super) fn owner_credential_ids(registry: &Registry) -> HashSet<String> {
    issued_for(
        registry,
        &[IssuanceCauseDto::Bootstrap, IssuanceCauseDto::OwnerRecovery],
    )
}

fn issued_for(registry: &Registry, causes: &[IssuanceCauseDto]) -> HashSet<String> {
    registry
        .transitions
        .iter()
        .filter(|transition| {
            matches!(&transition.cause, TransitionCauseDto::Issued { cause } if causes.contains(cause))
        })
        .map(|transition| transition.credential_id.clone())
        .collect()
}

pub(super) fn catalogue_membership(
    registry: &Registry,
) -> Result<&MembershipInputDto, LocalStoreError> {
    let owner_membership_id = registry
        .owner_membership_id
        .as_deref()
        .ok_or(LocalStoreError::NotInitialized)?;
    let owner = registry
        .memberships
        .iter()
        .find(|membership| membership.id == owner_membership_id)
        .ok_or(LocalStoreError::Corrupt)?;
    Ok(registry
        .memberships
        .iter()
        .find(|membership| {
            membership.organization_id == owner.organization_id
                && membership.principal_id == PANEL_PRINCIPAL
        })
        .unwrap_or(owner))
}

pub(super) fn live(metadata: &CredentialMetadataDto, at: u64) -> bool {
    metadata.revoked_at.is_none() && metadata.expires_at.is_none_or(|expiry| at < expiry)
}

pub(super) fn window_source<'a>(
    registry: &'a Registry,
    membership: &MembershipInputDto,
    at: u64,
) -> Result<&'a CredentialMetadataDto, LocalStoreError> {
    let windows = window_credential_ids(registry);
    registry
        .credentials
        .iter()
        .filter(|entry| {
            entry.metadata.principal_id == membership.principal_id
                && entry.metadata.organization_id == membership.organization_id
                && !windows.contains(&entry.metadata.id)
                && live(&entry.metadata, at)
        })
        .map(|entry| &entry.metadata)
        .max_by_key(|metadata| metadata.issued_at)
        .ok_or(LocalStoreError::Conflict)
}

fn window_grants(
    registry: &Registry,
    membership: &MembershipInputDto,
    known: &KnownWords,
    at: u64,
) -> Result<Vec<CredentialGrantDto>, LocalStoreError> {
    let source = window_source(registry, membership, at)?;
    let mut grants = source.grants.clone();
    let unknown = known.unknown_in(source)?;
    grants.retain(|grant| !unknown.contains(&grant.action));
    Ok(grants)
}

pub(super) fn check_window(
    registry: &Registry,
    request: &IssueCredentialRequest,
    window: &WindowCommit<'_>,
    known: &KnownWords,
    max_credentials: usize,
    max_receipts: usize,
) -> Result<(), LocalStoreError> {
    let minter = registry
        .credentials
        .iter()
        .find(|entry| entry.metadata.id == window.minter_credential_id)
        .ok_or(LocalStoreError::NotFound)?;
    if !live(&minter.metadata, request.issued_at)
        || minter.metadata.principal_id != request.issuer_principal_id
    {
        return Err(LocalStoreError::NotFound);
    }
    let catalogue = catalogue_membership(registry)?;
    if catalogue != &request.membership
        || window_grants(registry, catalogue, known, request.issued_at)? != request.grants
    {
        return Err(LocalStoreError::Conflict);
    }
    let windows = window_credential_ids(registry);
    let open = registry
        .credentials
        .iter()
        .filter(|entry| {
            windows.contains(&entry.metadata.id) && live(&entry.metadata, request.issued_at)
        })
        .count();
    if open >= WINDOW_LIMIT
        || registry.credentials.len() + RESERVED_ROOM >= max_credentials
        || registry.issue_receipts.len() + RESERVED_ROOM >= max_receipts
    {
        return Err(LocalStoreError::Capacity);
    }
    Ok(())
}

impl SignInStore {
    pub fn issue_window(
        &self,
        credential_id: String,
        minter_credential_id: &str,
        clock: &dyn Clock,
        lifetime_seconds: Option<u64>,
    ) -> Result<IssueCredentialOutcome, LocalStoreError> {
        let request =
            self.window_request(credential_id, minter_credential_id, clock.unix_seconds())?;
        self.commit_window(request, minter_credential_id, clock, lifetime_seconds)
    }

    pub(super) fn window_request(
        &self,
        credential_id: String,
        minter_credential_id: &str,
        read_at: u64,
    ) -> Result<IssueCredentialRequest, LocalStoreError> {
        let slot = self.file.registry()?;
        let current = slot.as_ref().ok_or(LocalStoreError::NotInitialized)?;
        let membership = catalogue_membership(current)?.clone();
        let principal = current
            .principals
            .iter()
            .find(|principal| principal.id == membership.principal_id)
            .ok_or(LocalStoreError::Corrupt)?
            .clone();
        let grants = window_grants(
            current,
            &membership,
            &KnownWords::new(self.file.grants.as_ref()),
            read_at,
        )?;
        let issuer_principal_id = current
            .credentials
            .iter()
            .find(|entry| entry.metadata.id == minter_credential_id)
            .ok_or(LocalStoreError::NotFound)?
            .metadata
            .principal_id
            .clone();
        Ok(IssueCredentialRequest {
            purpose: CredentialIssuePurpose::Product,
            request_id: credential_id.clone(),
            issuer_principal_id,
            credential_id,
            principal,
            membership,
            audience_id: current.gateway_id.clone(),
            issued_at: read_at,
            expires_at: None,
            grants,
        })
    }

    pub(super) fn commit_window(
        &self,
        request: IssueCredentialRequest,
        minter_credential_id: &str,
        clock: &dyn Clock,
        lifetime_seconds: Option<u64>,
    ) -> Result<IssueCredentialOutcome, LocalStoreError> {
        self.file.commit_issue(
            request,
            IssuePath::Window,
            super::IssueAdmission::Window(WindowCommit {
                minter_credential_id,
                clock,
                lifetime_seconds,
            }),
            self.file.slot()?,
        )
    }
}
