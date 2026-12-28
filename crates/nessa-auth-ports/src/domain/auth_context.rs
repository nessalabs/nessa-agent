use super::{AppNamespace, AudienceId, CredentialId, MembershipId, OrganizationId, PrincipalId};
use nessa_types::app_identity::ExtensionAppId;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuthContext {
    principal_id: PrincipalId,
    organization_id: OrganizationId,
    membership_id: MembershipId,
    credential_id: CredentialId,
    audience_id: AudienceId,
    app_namespace: AppNamespace,
}

impl AuthContext {
    pub(crate) fn new(
        principal_id: PrincipalId,
        organization_id: OrganizationId,
        membership_id: MembershipId,
        credential_id: CredentialId,
        audience_id: AudienceId,
    ) -> Self {
        Self {
            principal_id,
            organization_id,
            membership_id,
            credential_id,
            audience_id,
            app_namespace: AppNamespace::DEFAULT,
        }
    }

    pub(crate) fn with_verified_app(mut self, app: ExtensionAppId) -> Self {
        self.app_namespace = AppNamespace::Extension(app);
        self
    }

    pub fn principal_id(&self) -> &PrincipalId {
        &self.principal_id
    }
    pub fn organization_id(&self) -> &OrganizationId {
        &self.organization_id
    }
    pub fn membership_id(&self) -> &MembershipId {
        &self.membership_id
    }
    pub fn credential_id(&self) -> &CredentialId {
        &self.credential_id
    }
    pub fn audience_id(&self) -> &AudienceId {
        &self.audience_id
    }
    pub fn app_namespace(&self) -> &AppNamespace {
        &self.app_namespace
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_contains_only_stable_verified_selectors() {
        let context = AuthContext::new(
            PrincipalId::new("principal-1").unwrap(),
            OrganizationId::new("organization-1").unwrap(),
            MembershipId::new("membership-1").unwrap(),
            CredentialId::new("credential-1").unwrap(),
            AudienceId::new("server").unwrap(),
        );
        assert_eq!(context.membership_id().as_str(), "membership-1");
        assert_eq!(context.audience_id().as_str(), "server");
        assert_eq!(context.app_namespace(), &AppNamespace::Nessa);
    }
}
