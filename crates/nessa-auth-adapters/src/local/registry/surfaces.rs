use super::{
    validate_registry, windows::live, IssueAdmission, LocalStoreError, Registry, SignInStore,
    SURFACE_PREFIX,
};
use nessa_auth::application::{
    credential_admin::{CredentialIssuePurpose, IssueCredentialOutcome, IssueCredentialRequest},
    dto::{
        CredentialGrantDto, CredentialMetadataDto, IssuanceCauseDto, MembershipRoleDto,
        PrincipalKindDto, ResourceDto, TransitionCauseDto,
    },
    ports::{AccessError, AccessSnapshot, Decision, IssuePath, PolicyEvaluator},
};
use nessa_auth::domain::{Action, AuthContext, MembershipId, Resource};
use nessa_auth::for_stores::{with_owner_membership, with_panel_membership};
use nessa_types::permissions::{owner, person_and, GATEWAY_READER, MANAGE};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub const PANEL_SURFACE: &str = "nessa-panel";
pub const MCP_SURFACE: &str = "nessa-mcp";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum UpdateCause {
    GatewayStart,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct StoredPermissionUpdate {
    revision: u64,
    at: u64,
    cause: UpdateCause,
    credential_id: String,
    added: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PermissionUpdate {
    pub credential_id: String,
    pub added: Vec<String>,
}

pub fn given_to(surface_id: &str) -> Vec<&'static str> {
    match surface_id {
        PANEL_SURFACE => owner(),
        MCP_SURFACE => person_and(&[]),
        _ => GATEWAY_READER.to_vec(),
    }
}

fn role_for<'a>(mut actions: impl Iterator<Item = &'a str>) -> MembershipRoleDto {
    if actions.any(|action| MANAGE.contains(&action)) {
        MembershipRoleDto::Admin
    } else {
        MembershipRoleDto::Member
    }
}

pub(super) fn permission_updates_hold(registry: &Registry, limit: usize) -> bool {
    registry.permission_updates.len() <= limit
        && registry.permission_updates.iter().all(|update| {
            !update.added.is_empty()
                && update.revision <= registry.revision
                && registry
                    .credentials
                    .iter()
                    .any(|entry| entry.metadata.id == update.credential_id)
        })
        && registry.chosen_permissions.iter().all(|chosen| {
            registry
                .credentials
                .iter()
                .any(|entry| entry.metadata.id == *chosen)
        })
}

fn issued_as(registry: &Registry, credential_id: &str) -> Option<IssuanceCauseDto> {
    registry
        .transitions
        .iter()
        .filter(|transition| transition.credential_id == credential_id)
        .find_map(|transition| match transition.cause {
            TransitionCauseDto::Issued { cause } => Some(cause),
            TransitionCauseDto::Revoked { .. } => None,
        })
}

fn given_now(registry: &Registry, metadata: &CredentialMetadataDto) -> Vec<&'static str> {
    let surface = metadata.principal_id.strip_prefix(SURFACE_PREFIX);
    let own = |surface: &str| match surface {
        PANEL_SURFACE | MCP_SURFACE => {
            let given = given_to(surface);
            let role = role_for(given.iter().copied());
            let fits = registry.memberships.iter().any(|membership| {
                membership.principal_id == metadata.principal_id && membership.role == role
            });
            if fits {
                given
            } else {
                Vec::new()
            }
        }
        _ => Vec::new(),
    };
    if registry.chosen_permissions.contains(&metadata.id) {
        return Vec::new();
    }
    match issued_as(registry, &metadata.id) {
        Some(IssuanceCauseDto::Bootstrap | IssuanceCauseDto::OwnerRecovery) => owner(),
        Some(IssuanceCauseDto::SurfaceProvision) => surface.map(own).unwrap_or_default(),
        Some(IssuanceCauseDto::WindowIssue) => surface.map_or_else(owner, own),
        _ => Vec::new(),
    }
}

fn updates(registry: &Registry, at: u64) -> Vec<PermissionUpdate> {
    registry
        .credentials
        .iter()
        .map(|entry| &entry.metadata)
        .filter(|metadata| live(metadata, at))
        .filter_map(|metadata| {
            let added: Vec<String> = given_now(registry, metadata)
                .into_iter()
                .filter(|action| !metadata.grants.iter().any(|grant| grant.action == *action))
                .map(str::to_owned)
                .collect();
            (!added.is_empty()).then(|| PermissionUpdate {
                credential_id: metadata.id.clone(),
                added,
            })
        })
        .collect()
}

impl SignInStore {
    pub fn give_new_permissions(&self, at: u64) -> Result<Vec<PermissionUpdate>, LocalStoreError> {
        let mut slot = self.slot()?;
        let current = slot.as_ref().ok_or(LocalStoreError::NotInitialized)?;
        let updates = updates(current, at);
        if updates.is_empty() {
            return Ok(updates);
        }
        let mut next = current.clone();
        next.revision = next
            .revision
            .checked_add(1)
            .ok_or(LocalStoreError::Capacity)?;
        for update in &updates {
            let entry = next
                .credentials
                .iter_mut()
                .find(|entry| entry.metadata.id == update.credential_id)
                .ok_or(LocalStoreError::Corrupt)?;
            let resource = ResourceDto {
                organization_id: entry.metadata.organization_id.clone(),
                id: next.gateway_id.clone(),
            };
            entry
                .metadata
                .grants
                .extend(update.added.iter().map(|action| CredentialGrantDto {
                    action: action.clone(),
                    resource: resource.clone(),
                }));
            next.permission_updates.push(StoredPermissionUpdate {
                revision: next.revision,
                at,
                cause: UpdateCause::GatewayStart,
                credential_id: update.credential_id.clone(),
                added: update.added.clone(),
            });
        }
        if next.permission_updates.len() > self.file.config.max_receipts {
            return Err(LocalStoreError::Capacity);
        }
        validate_registry(&next, &self.file.config, self.file.grants.as_ref())
            .map_err(|_| LocalStoreError::Conflict)?;
        self.persist(&next)?;
        let revision = next.revision;
        *slot = Some(next.clone());
        self.publish_snapshot(next)?;
        self.publish_revision(revision);
        Ok(updates)
    }

    pub fn provision_surface(
        &self,
        surface_id: &str,
        request_id: String,
        credential_id: String,
        actions: Vec<String>,
        issued_at: u64,
        expires_at: Option<u64>,
    ) -> Result<IssueCredentialOutcome, LocalStoreError> {
        let request = self.surface_request(
            surface_id,
            request_id,
            credential_id,
            actions,
            issued_at,
            expires_at,
        )?;
        self.commit_issue(
            request,
            IssuePath::SurfaceProvision,
            IssueAdmission::Plain,
            self.slot()?,
        )
    }

    pub fn provision_chosen_surface(
        &self,
        surface_id: &str,
        request_id: String,
        credential_id: String,
        actions: Vec<String>,
        issued_at: u64,
        expires_at: Option<u64>,
    ) -> Result<IssueCredentialOutcome, LocalStoreError> {
        let request = self.surface_request(
            surface_id,
            request_id,
            credential_id,
            actions,
            issued_at,
            expires_at,
        )?;
        self.commit_issue(
            request,
            IssuePath::SurfaceProvision,
            IssueAdmission::Chosen,
            self.slot()?,
        )
    }

    fn surface_request(
        &self,
        surface_id: &str,
        request_id: String,
        credential_id: String,
        actions: Vec<String>,
        issued_at: u64,
        expires_at: Option<u64>,
    ) -> Result<IssueCredentialRequest, LocalStoreError> {
        let (mut principal, mut membership, audience_id) = {
            let slot = self.registry()?;
            let current = slot.as_ref().ok_or(LocalStoreError::NotInitialized)?;
            let owner_membership_id = current
                .owner_membership_id
                .as_deref()
                .ok_or(LocalStoreError::Conflict)?;
            let membership = current
                .memberships
                .iter()
                .find(|member| member.id == owner_membership_id)
                .ok_or(LocalStoreError::Corrupt)?
                .clone();
            let principal = current
                .principals
                .iter()
                .find(|principal| principal.id == membership.principal_id)
                .ok_or(LocalStoreError::Corrupt)?
                .clone();
            (principal, membership, current.gateway_id.clone())
        };
        if surface_id.is_empty()
            || !surface_id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        {
            return Err(LocalStoreError::Conflict);
        }
        let issuer_principal_id = principal.id.clone();
        principal.id = format!("{SURFACE_PREFIX}{surface_id}");
        principal.kind = PrincipalKindDto::Integration;
        principal.display_name = None;
        membership.role = role_for(actions.iter().map(String::as_str));
        membership.principal_id = principal.id.clone();
        membership.id = format!("{SURFACE_PREFIX}{surface_id}");
        let grants = actions
            .into_iter()
            .map(|action| CredentialGrantDto {
                action,
                resource: ResourceDto {
                    organization_id: membership.organization_id.clone(),
                    id: audience_id.clone(),
                },
            })
            .collect();
        Ok(IssueCredentialRequest {
            purpose: CredentialIssuePurpose::Product,
            request_id,
            issuer_principal_id,
            credential_id,
            principal,
            membership,
            audience_id,
            issued_at,
            expires_at,
            grants,
        })
    }
}

impl SignInStore {
    pub fn asking_whose(
        &self,
        policy: Arc<dyn PolicyEvaluator>,
    ) -> Result<Arc<dyn PolicyEvaluator>, LocalStoreError> {
        let registry = self.registry()?;
        let registry = registry.as_ref().ok_or(LocalStoreError::NotInitialized)?;
        let Some(owner) = &registry.owner_membership_id else {
            return Ok(policy);
        };
        let membership = |id: &str| MembershipId::new(id).map_err(|_| LocalStoreError::Corrupt);
        Ok(Arc::new(AskingWhose {
            owner: membership(owner)?,
            panel: membership(super::PANEL_PRINCIPAL)?,
            policy,
        }))
    }
}

struct AskingWhose {
    owner: MembershipId,
    panel: MembershipId,
    policy: Arc<dyn PolicyEvaluator>,
}

impl PolicyEvaluator for AskingWhose {
    fn evaluate(
        &self,
        context: &AuthContext,
        action: &Action,
        resource: &Resource,
        snapshot: &AccessSnapshot,
    ) -> Result<Decision, AccessError> {
        let owned = with_owner_membership(resource.clone(), self.owner.clone());
        let theirs = with_panel_membership(owned, self.panel.clone());
        self.policy.evaluate(context, action, &theirs, snapshot)
    }
}

#[cfg(test)]
#[path = "surfaces_tests.rs"]
mod tests;
