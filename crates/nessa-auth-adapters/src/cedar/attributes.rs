//! Typed projections of the Cedar schema's entity attributes.
//!
//! These adapter-owned records preserve domain ID and role types until conversion
//! to Cedar expressions. Only `into_cedar` methods know Cedar's attribute keys.

use super::entities::cedar_uid;
use cedar_policy::RestrictedExpression;
use nessa_auth::{
    application::ports::{AccessError, AccessSnapshot, IssuePath},
    domain::{
        Grant, IssuanceCause, MembershipId, MembershipRole, OrganizationId, PrincipalKind, Resource,
    },
};
use nessa_types::app_rights::AppMethodRight;
use std::collections::HashMap;

/// Attributes of a Nessa::Actor, projected from its current membership and the
/// grants its credential holds. The grants are facts; whether one covers a
/// request is the policy's question, not this adapter's.
pub(super) struct ActorAttributes<'a> {
    organization_id: &'a OrganizationId,
    role: MembershipRole,
    active: bool,
    grants: &'a [Grant],
    membership: &'a MembershipId,
    issuance: IssuanceCause,
    principal_kind: PrincipalKind,
}

impl<'a> From<&'a AccessSnapshot> for ActorAttributes<'a> {
    fn from(snapshot: &'a AccessSnapshot) -> Self {
        Self {
            organization_id: snapshot.membership.organization_id(),
            role: snapshot.membership.role(),
            active: snapshot.membership.is_active(),
            grants: snapshot.credential.grants(),
            membership: snapshot.membership.id(),
            issuance: snapshot.origin.cause(),
            principal_kind: snapshot.principal_kind,
        }
    }
}

impl ActorAttributes<'_> {
    pub(super) fn into_cedar(self) -> Result<HashMap<String, RestrictedExpression>, AccessError> {
        let role = role(self.role);
        let grants = self
            .grants
            .iter()
            .map(grant)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(HashMap::from([
            (
                "organizationId".to_owned(),
                RestrictedExpression::new_string(self.organization_id.as_str().to_owned()),
            ),
            (
                "role".to_owned(),
                RestrictedExpression::new_string(role.to_owned()),
            ),
            (
                "active".to_owned(),
                RestrictedExpression::new_bool(self.active),
            ),
            ("grants".to_owned(), RestrictedExpression::new_set(grants)),
            (
                "membershipId".to_owned(),
                RestrictedExpression::new_string(self.membership.as_str().to_owned()),
            ),
            (
                "issuance".to_owned(),
                RestrictedExpression::new_string(
                    match self.issuance {
                        IssuanceCause::Bootstrap => "bootstrap",
                        IssuanceCause::AdminIssue => "admin_issue",
                        IssuanceCause::AppIssue => "app_issue",
                        IssuanceCause::WebhookIssue => "webhook_issue",
                        IssuanceCause::DevicePairing => "device_pairing",
                        IssuanceCause::SurfaceProvision => "surface_provision",
                        IssuanceCause::OwnerRecovery => "owner_recovery",
                        IssuanceCause::WindowIssue => "window_issue",
                        IssuanceCause::ExternalSignIn => "external_sign_in",
                    }
                    .to_owned(),
                ),
            ),
            (
                "principalKind".to_owned(),
                RestrictedExpression::new_string(kind(self.principal_kind).to_owned()),
            ),
        ]))
    }
}

/// One credential grant as the schema's `Grant` record.
fn grant(grant: &Grant) -> Result<RestrictedExpression, AccessError> {
    let string = |value: &str| RestrictedExpression::new_string(value.to_owned());
    RestrictedExpression::new_record([
        ("action".to_owned(), string(grant.action().as_str())),
        (
            "resourceId".to_owned(),
            string(grant.resource().id().as_str()),
        ),
        (
            "organizationId".to_owned(),
            string(grant.resource().organization_id().as_str()),
        ),
    ])
    .map_err(|_| AccessError::Unavailable)
}

/// Attributes of a Nessa::Resource, projected from the authoritative resource.
pub(super) struct ResourceAttributes<'a> {
    resource: &'a Resource,
}

impl<'a> From<&'a Resource> for ResourceAttributes<'a> {
    fn from(resource: &'a Resource) -> Self {
        Self { resource }
    }
}

impl ResourceAttributes<'_> {
    /// Encode exactly the fields and value types declared for Resource in schema.json.
    pub(super) fn into_cedar(self) -> Result<HashMap<String, RestrictedExpression>, AccessError> {
        let mut attrs = HashMap::from([
            (
                "id".to_owned(),
                RestrictedExpression::new_string(self.resource.id().as_str().to_owned()),
            ),
            (
                "organizationId".to_owned(),
                RestrictedExpression::new_string(
                    self.resource.organization_id().as_str().to_owned(),
                ),
            ),
        ]);
        if let Some(owner) = nessa_auth::for_stores::owner_membership(self.resource) {
            attrs.insert(
                "ownerMembershipId".to_owned(),
                RestrictedExpression::new_string(owner.as_str().to_owned()),
            );
        }
        if let Some(panel) = nessa_auth::for_stores::panel_membership(self.resource) {
            attrs.insert(
                "panelMembershipId".to_owned(),
                RestrictedExpression::new_string(panel.as_str().to_owned()),
            );
        }
        if let Some(person) = nessa_auth::for_stores::account_person(self.resource) {
            attrs.insert(
                "accountPerson".to_owned(),
                RestrictedExpression::new_entity_uid(cedar_uid("Nessa::Actor", person.as_str())?),
            );
        }
        if let Some(call) = nessa_auth::for_stores::app_call(self.resource) {
            attrs.insert(
                "appMethod".to_owned(),
                RestrictedExpression::new_string(call.method.clone()),
            );
            if let Some(grant) = &call.grant {
                attrs.insert(
                    "appGrant".to_owned(),
                    RestrictedExpression::new_string(grant.clone()),
                );
            }
            attrs.insert(
                "appRights".to_owned(),
                RestrictedExpression::new_set(
                    call.rights
                        .iter()
                        .flat_map(|held| held.included())
                        .filter_map(|held| held.covers())
                        .map(right)
                        .collect::<Result<Vec<_>, _>>()?,
                ),
            );
            if let Some((need, reach)) = call.need {
                attrs.insert(
                    "appGroup".to_owned(),
                    RestrictedExpression::new_string(need.group.as_str().to_owned()),
                );
                attrs.insert(
                    "appAccess".to_owned(),
                    RestrictedExpression::new_string(need.access.as_str().to_owned()),
                );
                attrs.insert(
                    "appReach".to_owned(),
                    RestrictedExpression::new_string(reach.as_str().to_owned()),
                );
            }
            attrs.insert(
                "appAsks".to_owned(),
                RestrictedExpression::new_set(
                    call.asks
                        .iter()
                        .map(|ask| RestrictedExpression::new_string(ask.clone())),
                ),
            );
            if let Some(usage) = call.usage {
                attrs.insert(
                    "appConversations".to_owned(),
                    RestrictedExpression::new_long(clamp_long(usage.conversations)),
                );
                attrs.insert(
                    "appRunning".to_owned(),
                    RestrictedExpression::new_long(clamp_long(usage.running)),
                );
                attrs.insert(
                    "appStartsRun".to_owned(),
                    RestrictedExpression::new_bool(usage.starts_run),
                );
            }
        }
        Ok(attrs)
    }
}

fn right(held: AppMethodRight) -> Result<RestrictedExpression, AccessError> {
    RestrictedExpression::new_record(
        [
            ("group", held.group.as_str()),
            ("access", held.access.as_str()),
            ("reach", held.reach.as_str()),
        ]
        .map(|(key, value)| {
            (
                key.to_owned(),
                RestrictedExpression::new_string(value.to_owned()),
            )
        }),
    )
    .map_err(|_| AccessError::Unavailable)
}

/// A count as a Cedar long: one past what a long holds is still past every
/// limit a policy names.
fn clamp_long(count: u64) -> i64 {
    i64::try_from(count).unwrap_or(i64::MAX)
}

/// A membership role as the policies spell it.
pub(super) fn role(role: MembershipRole) -> &'static str {
    match role {
        MembershipRole::Admin => "admin",
        MembershipRole::Member => "member",
    }
}

/// A principal kind as the policies spell it.
pub(super) fn kind(kind: PrincipalKind) -> &'static str {
    match kind {
        PrincipalKind::Human => "human",
        PrincipalKind::Agent => "agent",
        PrincipalKind::Integration => "integration",
        PrincipalKind::Gateway => "gateway",
    }
}

/// An issuing path as the policies spell it in `context.path`.
pub(super) fn path(path: IssuePath) -> &'static str {
    match path {
        IssuePath::Bootstrap => "bootstrap",
        IssuePath::ProductIssue => "product",
        IssuePath::AppIssue => "app",
        IssuePath::WebhookIssue => "webhook",
        IssuePath::SurfaceProvision => "provision",
        IssuePath::OwnerRecovery => "recovery",
        IssuePath::Window => "window",
        IssuePath::ExternalSignIn => "external",
        IssuePath::StoredOnLoad => "stored",
    }
}
