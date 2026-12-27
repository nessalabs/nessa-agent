//! Structural validation for an app binding supplied by the credential owner.
//!
//! An issuance journal entry alone is not app approval. The approved binding
//! must be read separately from the same committed credential state. This
//! value does not check Cedar policy, verify a secret, or admit a session.
use super::{
    origin::CredentialOrigin,
    ports::{AccessError, AccessSnapshot, CredentialEvidence, PortFuture},
};
use crate::domain::{
    AudienceId, CredentialId, Initiator, IssuanceCause, OrganizationId, PrincipalId,
};
use nessa_types::{app_identity::ExtensionAppId, app_rights::PluginRight};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppRights(BTreeSet<PluginRight>);

impl AppRights {
    pub fn new(first: PluginRight, others: &[PluginRight]) -> Self {
        Self(
            std::iter::once(first)
                .chain(others.iter().copied())
                .collect(),
        )
    }

    pub(crate) fn restore(names: &[String]) -> Self {
        Self(
            names
                .iter()
                .filter_map(|name| PluginRight::named(name))
                .collect(),
        )
    }

    pub fn iter(&self) -> impl Iterator<Item = PluginRight> + '_ {
        self.0.iter().copied()
    }
}

/// One approved owner command. This is not a deserializable Product request.
pub struct IssueAppCredential {
    pub request_id: String,
    pub credential_id: CredentialId,
    pub app: ExtensionAppId,
    pub rights: AppRights,
    pub expires_at: u64,
}

/// Secret-free facts retained by the credential owner for one approved issue.
/// This input is for an authority adapter, not for Product request decoding.
pub struct ApprovedAppIssue {
    pub app: ExtensionAppId,
    pub rights: AppRights,
    pub organization: OrganizationId,
    pub audience: AudienceId,
    pub subject: PrincipalId,
    pub approving_owner: PrincipalId,
    pub person: PrincipalId,
    pub origin: CredentialOrigin,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppCredentialBinding {
    app: ExtensionAppId,
    rights: AppRights,
    person: PrincipalId,
}

impl AppCredentialBinding {
    /// Resolve the approval for this app credential in an existing access read.
    /// Missing app approval has no default: this seam is only for app lookups.
    pub fn lookup(
        snapshot: &AccessSnapshot,
        approval: Option<&ApprovedAppIssue>,
    ) -> Result<Self, AccessError> {
        let approval = approval.ok_or(AccessError::Unavailable)?;
        let credential = &snapshot.credential;
        if snapshot.origin.cause() != IssuanceCause::AppIssue
            || approval.origin != snapshot.origin
            || !snapshot.origin.matches(credential, snapshot.revision)
            || snapshot.origin.correlation().is_none()
            || snapshot.origin.transition().initiator()
                != &Initiator::Principal(approval.approving_owner.clone())
            || credential.organization_id() != &approval.organization
            || credential.audience_id() != &approval.audience
            || credential.principal_id() != &approval.subject
        {
            return Err(AccessError::IdentityMismatch);
        }
        Ok(Self {
            app: approval.app.clone(),
            rights: approval.rights.clone(),
            person: approval.person.clone(),
        })
    }

    pub fn app(&self) -> &ExtensionAppId {
        &self.app
    }

    pub fn person(&self) -> &PrincipalId {
        &self.person
    }

    pub fn rights(&self) -> &AppRights {
        &self.rights
    }
}

/// Current access and approved app scope read from one committed revision.
pub struct AppCredentialSnapshot {
    pub(crate) access: AccessSnapshot,
    pub(crate) binding: AppCredentialBinding,
}

/// App proof and revalidation, owned by the existing credential registry.
pub trait AppCredentials: Send + Sync {
    fn verify_app<'a>(
        &'a self,
        evidence: &'a CredentialEvidence,
        audience: &'a AudienceId,
    ) -> PortFuture<'a, AppCredentialSnapshot>;

    fn read_app<'a>(
        &'a self,
        credential: &'a CredentialId,
    ) -> PortFuture<'a, AppCredentialSnapshot>;

    fn live_app<'a>(
        &'a self,
        organization: &'a OrganizationId,
        principal: &'a PrincipalId,
        now: u64,
    ) -> PortFuture<'a, Option<AppCredentialSnapshot>>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppReach {
    pub app: ExtensionAppId,
    pub acts_for: PrincipalId,
    pub rights: AppRights,
}

pub trait AppReaches: Send + Sync {
    fn reach(
        &self,
        organization: &OrganizationId,
        principal: &PrincipalId,
        now: u64,
    ) -> Result<Option<AppReach>, AccessError>;
}

/// The namespace every app principal is minted in.
pub const APP_PRINCIPAL_PREFIX: &str = "app:";

/// Whether `principal` is named as an app's own: the cheap test for whose
/// work is governed. Only an app credential held by it proves it is one.
pub fn is_app_principal(principal: &PrincipalId) -> bool {
    principal.as_str().starts_with(APP_PRINCIPAL_PREFIX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        application::{
            dto::CredentialTransitionDto,
            ports::{Clock, Decision, PolicyEvaluator},
            session::{AuthenticateAppSession, ReadCurrentAppSession},
        },
        domain::{
            Action, AuthContext, Credential, CredentialTransition, Membership, MembershipId,
            MembershipRole, MembershipStatus, Resource, TransitionCause,
        },
    };
    use std::{
        future::Future,
        task::{Context, Poll, Waker},
    };

    fn fixture(id: &str, receipt: Option<&str>, app: &str) -> (AccessSnapshot, ApprovedAppIssue) {
        let subject = PrincipalId::new(id).unwrap();
        let organization = OrganizationId::new("organization").unwrap();
        let audience = AudienceId::new("gateway").unwrap();
        let approving_owner = PrincipalId::new("owner").unwrap();
        let credential = Credential::new(
            CredentialId::new(id).unwrap(),
            subject.clone(),
            organization.clone(),
            audience.clone(),
            10,
            20,
            Vec::new(),
        )
        .unwrap();
        let transition = CredentialTransition::new(
            credential.id().clone(),
            None,
            credential.lifecycle(),
            TransitionCause::Issued(IssuanceCause::AppIssue),
            Initiator::Principal(approving_owner.clone()),
            credential.issued_at(),
        )
        .unwrap();
        let origin = CredentialOrigin::restore(
            CredentialTransitionDto::record(&transition, 1, 1, receipt.map(str::to_owned)),
            &credential,
        )
        .unwrap();
        let membership = Membership::new(
            MembershipId::new(id).unwrap(),
            subject.clone(),
            organization.clone(),
            MembershipRole::Member,
            MembershipStatus::Active,
        );
        let snapshot = AccessSnapshot {
            credential,
            membership,
            origin: origin.clone(),
            revocation: None,
            principal_kind: crate::domain::PrincipalKind::Human,
            standing: crate::application::ports::PersonStanding::Active,
            view_revision: None,
            revision: 1,
        };
        let approval = ApprovedAppIssue {
            app: ExtensionAppId::new(app).unwrap(),
            rights: AppRights::new(PluginRight::SessionsRead, &[PluginRight::SessionsChange]),
            organization,
            audience,
            subject,
            person: approving_owner.clone(),
            approving_owner,
            origin,
        };
        (snapshot, approval)
    }

    struct Snapshots<'a> {
        entry: &'a AppCredentialSnapshot,
        current: &'a AppCredentialSnapshot,
    }

    fn copy_snapshot(snapshot: &AppCredentialSnapshot) -> AppCredentialSnapshot {
        AppCredentialSnapshot {
            access: snapshot.access.clone(),
            binding: snapshot.binding.clone(),
        }
    }

    impl AppCredentials for Snapshots<'_> {
        fn verify_app<'a>(
            &'a self,
            _: &'a CredentialEvidence,
            _: &'a AudienceId,
        ) -> PortFuture<'a, AppCredentialSnapshot> {
            Box::pin(async { Ok(copy_snapshot(self.entry)) })
        }

        fn read_app<'a>(&'a self, id: &'a CredentialId) -> PortFuture<'a, AppCredentialSnapshot> {
            Box::pin(async move {
                assert_eq!(id, self.entry.access.credential.id());
                Ok(copy_snapshot(self.current))
            })
        }

        fn live_app<'a>(
            &'a self,
            _: &'a OrganizationId,
            _: &'a PrincipalId,
            _: u64,
        ) -> PortFuture<'a, Option<AppCredentialSnapshot>> {
            Box::pin(async { Ok(None) })
        }
    }

    struct AppEntry;
    impl PolicyEvaluator for AppEntry {
        fn evaluate(
            &self,
            _: &AuthContext,
            action: &Action,
            _: &Resource,
            _: &AccessSnapshot,
        ) -> Result<Decision, AccessError> {
            assert_eq!(action.as_str(), "appCredential.enter");
            Ok(Decision::Allow)
        }
    }

    struct TestTime;
    impl Clock for TestTime {
        fn unix_milliseconds(&self) -> u64 {
            15_000
        }
    }

    fn ready<T>(future: impl Future<Output = T>) -> T {
        match std::pin::pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
            Poll::Ready(value) => value,
            Poll::Pending => panic!("synthetic snapshots must finish without waiting"),
        }
    }

    #[test]
    fn current_app_session_refuses_each_change_to_the_admitted_binding() {
        let snapshot = |receipt: &str, app: &str, operation: PluginRight, revision| {
            let (mut access, mut approval) = fixture("fixture", Some(receipt), app);
            access.revision = revision;
            approval.rights = AppRights::new(operation, &[]);
            // Each pair is internally valid at its own revision. Only the
            // admitted session's original facts distinguish the fresh cases.
            let binding = AppCredentialBinding::lookup(&access, Some(&approval)).unwrap();
            AppCredentialSnapshot { access, binding }
        };
        let initial = snapshot("approval", "notebook", PluginRight::SessionsRead, 2);
        let original = Snapshots {
            entry: &initial,
            current: &initial,
        };
        let session = ready(
            AuthenticateAppSession {
                credentials: &original,
                clock: &TestTime,
                policy: &AppEntry,
            }
            .execute(
                &CredentialEvidence::new(b"synthetic-app-proof".to_vec()).unwrap(),
                initial.access.credential.audience_id(),
            ),
        )
        .unwrap();
        let reread = |current: &AppCredentialSnapshot| {
            let supplied = Snapshots {
                entry: &initial,
                current,
            };
            ready(
                ReadCurrentAppSession {
                    credentials: &supplied,
                    clock: &TestTime,
                }
                .execute(&session),
            )
        };
        let unchanged = snapshot("approval", "notebook", PluginRight::SessionsRead, 3);
        assert_eq!(reread(&unchanged), Ok(initial.binding.clone()));
        for (field, fresh) in [
            (
                "origin",
                snapshot("other-approval", "notebook", PluginRight::SessionsRead, 3),
            ),
            (
                "namespace",
                snapshot("approval", "calendar", PluginRight::SessionsRead, 3),
            ),
            (
                "rights",
                snapshot("approval", "notebook", PluginRight::SessionsChange, 3),
            ),
        ] {
            assert_eq!(
                reread(&fresh),
                Err(AccessError::IdentityMismatch),
                "{field}"
            );
        }
        let stale = snapshot("approval", "calendar", PluginRight::SessionsRead, 1);
        assert_eq!(reread(&stale), Err(AccessError::StaleRevision));
    }

    #[test]
    fn lookup_exposes_the_exact_approved_extension_and_operations() {
        let (snapshot, approval) = fixture("credential-a", Some("approve-a"), "notebook");
        let binding = AppCredentialBinding::lookup(&snapshot, Some(&approval)).unwrap();
        assert_eq!(binding.app().as_str(), "notebook");
        assert_eq!(
            binding.rights().iter().collect::<Vec<_>>(),
            [PluginRight::SessionsRead, PluginRight::SessionsChange]
        );
    }

    #[test]
    fn lookup_needs_an_approval_and_a_correlated_owner_issuance() {
        let (snapshot, _) = fixture("credential-a", Some("approve-a"), "notebook");
        assert!(matches!(
            AppCredentialBinding::lookup(&snapshot, None),
            Err(AccessError::Unavailable)
        ));
        let (snapshot, approval) = fixture("credential-a", None, "notebook");
        assert!(matches!(
            AppCredentialBinding::lookup(&snapshot, Some(&approval)),
            Err(AccessError::IdentityMismatch)
        ));
    }

    #[test]
    fn lookup_refuses_a_different_credential_or_issue_receipt() {
        let (snapshot, _) = fixture("credential-a", Some("approve-a"), "notebook");
        let (_, other_app) = fixture("credential-b", Some("approve-b"), "calendar");
        let (_, other_receipt) = fixture("credential-a", Some("approve-b"), "notebook");
        for approval in [&other_app, &other_receipt] {
            assert!(matches!(
                AppCredentialBinding::lookup(&snapshot, Some(approval)),
                Err(AccessError::IdentityMismatch)
            ));
        }
    }

    #[test]
    fn lookup_refuses_owner_binding_mismatch_or_future_issue() {
        let (mut snapshot, mut approval) = fixture("credential-a", Some("approve-a"), "notebook");
        approval.approving_owner = PrincipalId::new("another-owner").unwrap();
        assert!(matches!(
            AppCredentialBinding::lookup(&snapshot, Some(&approval)),
            Err(AccessError::IdentityMismatch)
        ));
        approval.approving_owner = PrincipalId::new("owner").unwrap();
        approval.audience = AudienceId::new("another-gateway").unwrap();
        assert!(matches!(
            AppCredentialBinding::lookup(&snapshot, Some(&approval)),
            Err(AccessError::IdentityMismatch)
        ));
        approval.audience = AudienceId::new("gateway").unwrap();
        snapshot.revision = 0;
        assert!(matches!(
            AppCredentialBinding::lookup(&snapshot, Some(&approval)),
            Err(AccessError::IdentityMismatch)
        ));
    }
}
