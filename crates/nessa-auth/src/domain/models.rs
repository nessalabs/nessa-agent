use super::{
    Action, AudienceId, CredentialId, CredentialLifecycle, CredentialTransition, DomainError,
    Initiator, IssuanceCause, MembershipId, OrganizationId, PrincipalId, ResourceId,
    RevocationCause, Supersession, TransitionCause,
};
use nessa_types::app_rights::{AppMethodRight, AppRightReach, PluginRight};

pub(crate) const ENVIRONMENT_SERVE: &str = "environment.serve";

pub use nessa_auth_core::membership::{MembershipRole, MembershipStatus, PrincipalKind};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Principal {
    id: PrincipalId,
    kind: PrincipalKind,
}

impl Principal {
    pub fn new(id: PrincipalId, kind: PrincipalKind) -> Self {
        Self { id, kind }
    }

    pub fn id(&self) -> &PrincipalId {
        &self.id
    }

    pub fn kind(&self) -> PrincipalKind {
        self.kind
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Organization {
    id: OrganizationId,
}

impl Organization {
    pub fn new(id: OrganizationId) -> Self {
        Self { id }
    }

    pub fn id(&self) -> &OrganizationId {
        &self.id
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Membership {
    id: MembershipId,
    principal_id: PrincipalId,
    organization_id: OrganizationId,
    role: MembershipRole,
    status: MembershipStatus,
}

impl Membership {
    pub fn new(
        id: MembershipId,
        principal_id: PrincipalId,
        organization_id: OrganizationId,
        role: MembershipRole,
        status: MembershipStatus,
    ) -> Self {
        Self {
            id,
            principal_id,
            organization_id,
            role,
            status,
        }
    }

    pub fn id(&self) -> &MembershipId {
        &self.id
    }
    pub fn principal_id(&self) -> &PrincipalId {
        &self.principal_id
    }
    pub fn organization_id(&self) -> &OrganizationId {
        &self.organization_id
    }
    pub fn role(&self) -> MembershipRole {
        self.role
    }
    pub fn status(&self) -> MembershipStatus {
        self.status
    }
    pub fn is_active(&self) -> bool {
        self.status == MembershipStatus::Active
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Resource {
    organization_id: OrganizationId,
    id: ResourceId,
    owner_membership: Option<MembershipId>,
    panel_membership: Option<MembershipId>,
    account_person: Option<PrincipalId>,
    app_call: Option<AppCall>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppCall {
    pub method: String,
    pub rights: Vec<PluginRight>,
    pub need: Option<(AppMethodRight, AppRightReach)>,
    pub asks: Vec<String>,
    pub usage: Option<AppCallUsage>,
}

impl AppCall {
    pub const CREATES: &str = "sessions.create";
    pub const SENDS: &str = "sessions.send";
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AppCallUsage {
    pub conversations: u64,
    pub running: u64,
    pub starts_run: bool,
}

impl Resource {
    pub fn new(organization_id: OrganizationId, id: ResourceId) -> Self {
        Self {
            organization_id,
            id,
            owner_membership: None,
            panel_membership: None,
            account_person: None,
            app_call: None,
        }
    }

    pub(crate) fn with_owner_membership(mut self, owner: MembershipId) -> Self {
        self.owner_membership = Some(owner);
        self
    }

    pub(crate) fn owner_membership(&self) -> Option<&MembershipId> {
        self.owner_membership.as_ref()
    }

    pub(crate) fn with_panel_membership(mut self, panel: MembershipId) -> Self {
        self.panel_membership = Some(panel);
        self
    }

    pub(crate) fn panel_membership(&self) -> Option<&MembershipId> {
        self.panel_membership.as_ref()
    }

    #[must_use]
    pub fn with_account_person(mut self, person: PrincipalId) -> Self {
        self.account_person = Some(person);
        self
    }

    pub(crate) fn account_person(&self) -> Option<&PrincipalId> {
        self.account_person.as_ref()
    }

    pub(crate) fn with_app_call(mut self, call: AppCall) -> Self {
        self.app_call = Some(call);
        self
    }

    pub(crate) fn app_call(&self) -> Option<&AppCall> {
        self.app_call.as_ref()
    }

    pub fn organization_id(&self) -> &OrganizationId {
        &self.organization_id
    }
    pub fn id(&self) -> &ResourceId {
        &self.id
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Grant {
    action: Action,
    resource: Resource,
}

impl Grant {
    pub fn new(action: Action, resource: Resource) -> Self {
        Self { action, resource }
    }
    pub fn action(&self) -> &Action {
        &self.action
    }
    pub fn resource(&self) -> &Resource {
        &self.resource
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Credential {
    id: CredentialId,
    principal_id: PrincipalId,
    organization_id: OrganizationId,
    audience_id: AudienceId,
    lifecycle: CredentialLifecycle,
    grants: Vec<Grant>,
}

impl Credential {
    pub fn new(
        id: CredentialId,
        principal_id: PrincipalId,
        organization_id: OrganizationId,
        audience_id: AudienceId,
        issued_at: u64,
        expires_at: impl Into<Option<u64>>,
        grants: Vec<Grant>,
    ) -> Result<Self, DomainError> {
        let lifecycle = CredentialLifecycle::new(issued_at, expires_at.into())?;
        if grants
            .iter()
            .any(|grant| grant.resource().organization_id() != &organization_id)
        {
            return Err(DomainError::GrantOrganizationMismatch);
        }
        Ok(Self {
            id,
            principal_id,
            organization_id,
            audience_id,
            lifecycle,
            grants,
        })
    }

    pub fn id(&self) -> &CredentialId {
        &self.id
    }
    pub fn principal_id(&self) -> &PrincipalId {
        &self.principal_id
    }
    pub fn organization_id(&self) -> &OrganizationId {
        &self.organization_id
    }
    pub fn audience_id(&self) -> &AudienceId {
        &self.audience_id
    }
    pub fn issued_at(&self) -> u64 {
        self.lifecycle.issued_at
    }
    pub fn expires_at(&self) -> Option<u64> {
        self.lifecycle.expires_at
    }
    pub fn revoked_at(&self) -> Option<u64> {
        self.lifecycle.revoked_at
    }
    pub fn grants(&self) -> &[Grant] {
        &self.grants
    }

    pub fn is_valid_at(&self, now: u64) -> bool {
        self.lifecycle.is_valid_at(now)
    }

    pub fn lifecycle(&self) -> CredentialLifecycle {
        self.lifecycle
    }

    pub fn issued(
        &self,
        cause: IssuanceCause,
        initiator: Initiator,
    ) -> Result<CredentialTransition, DomainError> {
        CredentialTransition::new(
            self.id.clone(),
            None,
            self.lifecycle,
            TransitionCause::Issued(cause),
            initiator,
            self.lifecycle.issued_at,
        )
    }

    pub fn restore_revoked_at(&mut self, revoked_at: u64) -> Result<(), DomainError> {
        self.lifecycle.record_revocation(revoked_at).map(|_| ())
    }

    pub fn revoke(
        &mut self,
        revoked_at: u64,
        initiator: Initiator,
    ) -> Result<Option<CredentialTransition>, DomainError> {
        let before = self.lifecycle;
        if !self.lifecycle.record_revocation(revoked_at)? {
            return Ok(None);
        }
        Ok(Some(
            CredentialTransition::new(
                self.id.clone(),
                Some(before),
                self.lifecycle,
                TransitionCause::Revoked(RevocationCause::Explicit),
                initiator,
                revoked_at,
            )
            .expect("an accepted revocation satisfies the transition rule"),
        ))
    }

    pub fn supersede(
        &mut self,
        at: u64,
        by: CredentialId,
        kind: Supersession,
        initiator: Initiator,
    ) -> Option<CredentialTransition> {
        let before = self.lifecycle;
        self.lifecycle.record_supersession(at)?;
        Some(
            CredentialTransition::new(
                self.id.clone(),
                Some(before),
                self.lifecycle,
                TransitionCause::Revoked(RevocationCause::Superseded { by, kind }),
                initiator,
                at,
            )
            .expect("an accepted supersession satisfies the transition rule"),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn credential(grant_organization: &str) -> Result<Credential, DomainError> {
        Credential::new(
            CredentialId::new("credential-1").unwrap(),
            PrincipalId::new("principal-1").unwrap(),
            OrganizationId::new("organization-1").unwrap(),
            AudienceId::new("server").unwrap(),
            100,
            200,
            vec![Grant::new(
                Action::new("sessions.history").unwrap(),
                Resource::new(
                    OrganizationId::new(grant_organization).unwrap(),
                    ResourceId::new("conversation-1").unwrap(),
                ),
            )],
        )
    }

    #[test]
    fn absent_expiry_still_enforces_issuance_and_revocation() {
        let mut credential = credential("organization-1").unwrap();
        credential.lifecycle.expires_at = None;
        assert!(!credential.is_valid_at(99));
        assert!(credential.is_valid_at(100 + 7 * 24 * 60 * 60));
        assert!(credential.is_valid_at(u64::MAX));
        credential.revoke(150, Initiator::LocalOperator).unwrap();
        assert!(!credential.is_valid_at(u64::MAX));
    }

    #[test]
    fn credential_is_valid_only_inside_its_unrevoked_lifetime() {
        let mut credential = credential("organization-1").unwrap();
        assert!(!credential.is_valid_at(99));
        assert!(credential.is_valid_at(100));
        assert!(credential.is_valid_at(199));
        assert!(!credential.is_valid_at(200));

        credential.revoke(150, Initiator::LocalOperator).unwrap();
        assert!(!credential.is_valid_at(149));
    }

    #[test]
    fn repeated_revocation_preserves_the_first_recorded_time_and_evidence() {
        let mut credential = credential("organization-1").unwrap();
        let first = credential
            .revoke(250, Initiator::LocalOperator)
            .unwrap()
            .expect("first revocation yields evidence");
        assert_eq!(first.before().unwrap().revoked_at, None);
        assert_eq!(first.after().revoked_at, Some(250));
        assert_eq!(
            first.cause(),
            &TransitionCause::Revoked(RevocationCause::Explicit)
        );
        assert_eq!(first.at(), 250);
        assert_eq!(credential.revoke(0, Initiator::LocalOperator), Ok(None));
        assert_eq!(credential.revoked_at(), Some(250));
    }

    #[test]
    fn explicit_revocation_before_issuance_is_refused_with_the_request_time() {
        let mut credential = credential("organization-1").unwrap();
        assert_eq!(
            credential.revoke(99, Initiator::LocalOperator),
            Err(DomainError::RevokedBeforeIssued {
                issued_at: 100,
                revoked_at: 99
            })
        );
        assert_eq!(credential.revoked_at(), None);
    }

    #[test]
    fn supersession_clamps_forward_and_names_its_replacement() {
        let mut credential = credential("organization-1").unwrap();
        let by = CredentialId::new("credential-2").unwrap();
        let initiator = Initiator::Principal(PrincipalId::new("owner").unwrap());
        let evidence = credential
            .supersede(50, by.clone(), Supersession::Provision, initiator.clone())
            .expect("first supersession yields evidence");
        assert_eq!(credential.revoked_at(), Some(100));
        assert_eq!(evidence.after().revoked_at, Some(100));
        assert_eq!(evidence.at(), 50);
        assert_eq!(
            evidence.cause(),
            &TransitionCause::Revoked(RevocationCause::Superseded {
                by,
                kind: Supersession::Provision
            })
        );
        assert_eq!(evidence.initiator(), &initiator);
        let again = CredentialId::new("credential-3").unwrap();
        assert!(credential
            .supersede(300, again, Supersession::OwnerRecovery, initiator)
            .is_none());
        assert_eq!(credential.revoked_at(), Some(100));
    }

    #[test]
    fn issuance_evidence_describes_the_fresh_credential() {
        let credential = credential("organization-1").unwrap();
        let evidence = credential
            .issued(IssuanceCause::Bootstrap, Initiator::LocalOperator)
            .unwrap();
        assert_eq!(evidence.credential_id(), credential.id());
        assert_eq!(evidence.before(), None);
        assert_eq!(evidence.after(), &credential.lifecycle());
        assert_eq!(
            evidence.cause(),
            &TransitionCause::Issued(IssuanceCause::Bootstrap)
        );
        assert_eq!(evidence.at(), 100);
    }

    #[test]
    fn grant_must_belong_to_credential_organization() {
        assert_eq!(
            credential("organization-2"),
            Err(DomainError::GrantOrganizationMismatch)
        );
    }
}
