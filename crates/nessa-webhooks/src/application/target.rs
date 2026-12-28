use nessa_auth_ports::application::ports::AccessSnapshot;
use nessa_auth_ports::domain::{CredentialId, OrganizationId, PrincipalId, Resource};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub credential: CredentialId,
    pub principal: PrincipalId,
    pub organization: OrganizationId,
    pub owner: PrincipalId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TargetInvalid;

pub fn validate_target_snapshot(
    snapshot: &AccessSnapshot,
    target: &Target,
    gateway: &Resource,
    now_seconds: u64,
) -> Result<(), TargetInvalid> {
    let named = &snapshot.credential;
    if named.id() != &target.credential
        || named.principal_id() != &target.principal
        || named.organization_id() != &target.organization
        || named.audience_id().as_str() != gateway.id().as_str()
        || named.organization_id() != gateway.organization_id()
        || snapshot.membership.principal_id() != &target.principal
        || snapshot.membership.organization_id() != &target.organization
        || !snapshot.membership.is_active()
        || !named.is_valid_at(now_seconds)
    {
        return Err(TargetInvalid);
    }
    Ok(())
}
