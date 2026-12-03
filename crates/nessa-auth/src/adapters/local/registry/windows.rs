//! A browser signed in with a login link joins the principal the desktop
//! window lists chats as (`docs/state/services/host/startup/browser-window-credential.md`).
//! Every check that decides whether a window may be issued runs under the
//! registry's write lock, in the same commit that issues it.

use super::{LocalCredentialStore, LocalStoreError, Registry, PANEL_PRINCIPAL};
use crate::application::{
    credential_admin::{CredentialIssuePurpose, IssueCredentialOutcome, IssueCredentialRequest},
    dto::{
        CredentialGrantDto, CredentialMetadataDto, IssuanceCauseDto, MembershipInputDto,
        TransitionCauseDto,
    },
    ports::IssuePath,
};
use std::collections::HashSet;

/// How many window credentials may be live at once.
pub(super) const WINDOW_LIMIT: usize = 32;
/// Credential and receipt slots a claim leaves free, so windows never take
/// the room the operator's provisioning and recovery need.
pub(super) const RESERVED_ROOM: usize = 16;

/// The waiting code's minter, checked when its claim commits.
pub(super) struct WindowCommit<'a> {
    pub(super) minter_credential_id: &'a str,
}

/// Ids of every credential a claim issued, by its recorded issuance cause.
pub(super) fn window_credential_ids(registry: &Registry) -> HashSet<String> {
    registry
        .transitions
        .iter()
        .filter(|transition| {
            matches!(
                transition.cause,
                TransitionCauseDto::Issued {
                    cause: IssuanceCauseDto::WindowIssue
                }
            )
        })
        .map(|transition| transition.credential_id.clone())
        .collect()
}

/// The membership the desktop window lists chats as: the panel's in the
/// owner's organization when it is provisioned, otherwise the owner's.
pub(super) fn catalogue_membership(
    registry: &Registry,
) -> Result<&MembershipInputDto, LocalStoreError> {
    let owner = registry
        .memberships
        .iter()
        .find(|membership| membership.id == registry.owner_membership_id)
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

fn live(metadata: &CredentialMetadataDto, at: u64) -> bool {
    metadata.revoked_at.is_none() && metadata.expires_at.is_none_or(|expiry| at < expiry)
}

/// The grants a window copies: those of the catalogue owner's newest live
/// credential that is not itself a window.
fn window_grants(
    registry: &Registry,
    membership: &MembershipInputDto,
    at: u64,
) -> Result<Vec<CredentialGrantDto>, LocalStoreError> {
    let windows = window_credential_ids(registry);
    Ok(registry
        .credentials
        .iter()
        .filter(|entry| {
            entry.metadata.principal_id == membership.principal_id
                && entry.metadata.organization_id == membership.organization_id
                && !windows.contains(&entry.metadata.id)
                && live(&entry.metadata, at)
        })
        .max_by_key(|entry| entry.metadata.issued_at)
        .ok_or(LocalStoreError::Conflict)?
        .metadata
        .grants
        .clone())
}

/// Refuses the claim unless its minter is still live, the catalogue owner and
/// its grants are still the ones the request names, and the registry has room.
pub(super) fn check_window(
    registry: &Registry,
    request: &IssueCredentialRequest,
    window: &WindowCommit<'_>,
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
        || window_grants(registry, catalogue, request.issued_at)? != request.grants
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

impl LocalCredentialStore {
    /// Issue a browser window's credential to the catalogue owner, with the
    /// grants its own live credential carries. `credential_id` is also the
    /// request id. Nothing else the registry holds changes.
    pub fn issue_window(
        &self,
        credential_id: String,
        minter_credential_id: &str,
        issued_at: u64,
        expires_at: Option<u64>,
    ) -> Result<IssueCredentialOutcome, LocalStoreError> {
        let request =
            self.window_request(credential_id, minter_credential_id, issued_at, expires_at)?;
        self.commit_window(request, minter_credential_id)
    }

    /// The request a claim commits, read before the write lock is taken.
    pub(super) fn window_request(
        &self,
        credential_id: String,
        minter_credential_id: &str,
        issued_at: u64,
        expires_at: Option<u64>,
    ) -> Result<IssueCredentialRequest, LocalStoreError> {
        let slot = self.registry()?;
        let current = slot.as_ref().ok_or(LocalStoreError::NotInitialized)?;
        let membership = catalogue_membership(current)?.clone();
        let principal = current
            .principals
            .iter()
            .find(|principal| principal.id == membership.principal_id)
            .ok_or(LocalStoreError::Corrupt)?
            .clone();
        let grants = window_grants(current, &membership, issued_at)?;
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
            issued_at,
            expires_at,
            grants,
        })
    }

    /// Commits a window request; `check_window` reruns every check under the
    /// write lock.
    pub(super) fn commit_window(
        &self,
        request: IssueCredentialRequest,
        minter_credential_id: &str,
    ) -> Result<IssueCredentialOutcome, LocalStoreError> {
        self.commit_issue(
            request,
            IssuePath::Window,
            super::IssueAdmission::Window(WindowCommit {
                minter_credential_id,
            }),
        )
    }
}
