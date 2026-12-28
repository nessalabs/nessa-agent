use crate::application::app_credential::{AppCredentialBinding, AppCredentialSnapshot, AppRights};
use crate::application::ports::AccessSnapshot;
use crate::application::session::GuestSession;
use crate::domain::org_statement::{OrgStatement, VerifiedStatement};
use crate::domain::{CredentialId, MembershipId, PrincipalId, Resource};

pub use crate::domain::models::{AppCall, AppCallUsage};

pub const ENVIRONMENT_SERVE: &str = crate::domain::models::ENVIRONMENT_SERVE;

pub fn lower_hex_encode<const N: usize>(bytes: &[u8; N]) -> String {
    crate::domain::lower_hex::encode(bytes)
}

pub fn lower_hex_decode<const N: usize>(text: &str) -> Option<[u8; N]> {
    crate::domain::lower_hex::decode(text)
}

pub fn verified_statement(statement: OrgStatement, sealed: String) -> VerifiedStatement {
    VerifiedStatement::signature_checked(statement, sealed)
}

pub fn bind_guest_session(session: GuestSession, credential: CredentialId) -> GuestSession {
    session.bound_to(credential)
}

pub fn with_owner_membership(resource: Resource, owner: MembershipId) -> Resource {
    resource.with_owner_membership(owner)
}

pub fn owner_membership(resource: &Resource) -> Option<&MembershipId> {
    resource.owner_membership()
}

pub fn with_panel_membership(resource: Resource, panel: MembershipId) -> Resource {
    resource.with_panel_membership(panel)
}

pub fn panel_membership(resource: &Resource) -> Option<&MembershipId> {
    resource.panel_membership()
}

pub fn account_person(resource: &Resource) -> Option<&PrincipalId> {
    resource.account_person()
}

pub fn app_call(resource: &Resource) -> Option<&AppCall> {
    resource.app_call()
}

#[cfg(feature = "contract-tests")]
pub fn with_app_call(resource: Resource, call: AppCall) -> Resource {
    resource.with_app_call(call)
}

#[cfg(feature = "contract-tests")]
pub fn auth_context(
    principal_id: PrincipalId,
    organization_id: crate::domain::OrganizationId,
    membership_id: MembershipId,
    credential_id: CredentialId,
    audience_id: crate::domain::AudienceId,
) -> crate::domain::AuthContext {
    crate::domain::AuthContext::new(
        principal_id,
        organization_id,
        membership_id,
        credential_id,
        audience_id,
    )
}

pub fn restore_app_rights(names: &[String]) -> AppRights {
    AppRights::restore(names)
}

pub fn app_credential_snapshot(
    access: AccessSnapshot,
    binding: AppCredentialBinding,
) -> AppCredentialSnapshot {
    AppCredentialSnapshot { access, binding }
}
