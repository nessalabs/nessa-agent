//! Durable app consent, owned by the same transaction as credential issuance.
//! Ordinary Product proof and session entry do not admit this issuance.

use super::{
    access_snapshot, check_secret, issue_fingerprint, parse_token, windows::catalogue_membership,
    LocalStoreError, Registry, RegistryFile, StoredCredential, StoredProof,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use nessa_auth::{
    application::{
        app_credential::{
            AppCredentialBinding, AppCredentialSnapshot, AppCredentials, AppReach, AppReaches,
            ApprovedAppIssue, IssueAppCredential,
        },
        credential_admin::{
            CredentialIssuePurpose, IssueCredentialOutcome, IssueCredentialRequest,
        },
        dto::{
            CredentialGrantDto, MembershipInputDto, MembershipRoleDto, MembershipStateDto,
            PrincipalInputDto, PrincipalKindDto, ResourceDto,
        },
        ports::{
            AccessError, AccessSnapshot, Clock, CredentialEvidence, Decision, IssuePath,
            PolicyEvaluator, PortFuture,
        },
        session::{AuthenticatedSession, ReadCurrentSession},
    },
    domain::{
        Action, AudienceId, CredentialId, DomainError, MembershipId, OrganizationId, PrincipalId,
        Resource, ResourceId,
    },
};
use nessa_types::app_identity::ExtensionAppId;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::sync::Arc;

pub struct AppStore {
    file: Arc<RegistryFile>,
}

impl AppStore {
    pub fn new(file: Arc<RegistryFile>) -> Self {
        Self { file }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(super) enum AppProof {
    AppBearer {
        verifier: String,
        scope: StoredAppScope,
    },
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct StoredAppScope {
    app_id: String,
    operations: Vec<String>,
}

pub(super) struct AppIssueCommit<'a> {
    pub(super) clock: &'a dyn Clock,
    pub(super) approval_deadline: Option<u64>,
    pub(super) scope: StoredAppScope,
    pub(super) observed_revision: u64,
}

impl AppStore {
    /// The principal `app` has under this registry's owner, in
    /// `organization` at `audience`: the one its credentials sign in as, and
    /// the owner of every conversation it starts. The same whether or not
    /// it holds a credential now, so the owner can still find and stop what
    /// it started after a revoke.
    pub fn app_principal_for(
        &self,
        organization: &OrganizationId,
        audience: &AudienceId,
        app: &ExtensionAppId,
    ) -> Result<PrincipalId, LocalStoreError> {
        let owner = self
            .file
            .with_published_registry(owner_principal)
            .map_err(|_| LocalStoreError::Corrupt)?;
        app_principal(&owner, organization, audience, app).map_err(|_| LocalStoreError::Corrupt)
    }

    /// Commit the app and exact operations selected by an authenticated owner.
    /// This is a local auth operation, not a Product method. The approved
    /// credential is not accepted by the ordinary Product verifier.
    pub async fn issue_app(
        &self,
        session: &AuthenticatedSession,
        approval: IssueAppCredential,
        clock: &dyn Clock,
        policy: &dyn PolicyEvaluator,
    ) -> Result<IssueCredentialOutcome, LocalStoreError> {
        let access = self.file.access_reader();
        let snapshot = ReadCurrentSession {
            access: &access,
            clock,
        }
        .execute(session)
        .await
        .map_err(|_| LocalStoreError::Conflict)?;
        let context = session.context();
        let (owner_membership, owner_principal, panel_membership) = self
            .file
            .with_published_registry(|registry| {
                if registry.revision != snapshot.revision {
                    return Err(AccessError::StaleRevision);
                }
                let owner_membership_id = registry
                    .owner_membership_id
                    .as_deref()
                    .ok_or(AccessError::Unavailable)?;
                let owner =
                    MembershipId::new(owner_membership_id).map_err(|_| AccessError::Unavailable)?;
                let owner_principal = owner_principal(registry)?;
                let panel = owner_panel(registry)
                    .map(|panel| MembershipId::new(&panel.id))
                    .transpose()
                    .map_err(|_| AccessError::Unavailable)?;
                Ok((owner, owner_principal, panel))
            })
            .map_err(|_| LocalStoreError::Conflict)?;
        let action = Action::new("appCredential.issue").map_err(|_| LocalStoreError::Corrupt)?;
        let mut resource = nessa_auth::for_stores::with_owner_membership(
            Resource::new(
                context.organization_id().clone(),
                ResourceId::new(context.audience_id().as_str())
                    .map_err(|_| LocalStoreError::Corrupt)?,
            ),
            owner_membership,
        );
        if let Some(panel) = panel_membership {
            resource = nessa_auth::for_stores::with_panel_membership(resource, panel);
        }
        if policy.evaluate(context, &action, &resource, &snapshot) != Ok(Decision::Allow) {
            return Err(LocalStoreError::Conflict);
        }
        let now = clock.unix_seconds();
        if now >= approval.expires_at {
            return Err(LocalStoreError::Conflict);
        }
        // The app is the owner's, whichever of the owner's surfaces approved
        // it, so its conversations stay its own across a re-issue.
        let principal = app_principal(
            &owner_principal,
            context.organization_id(),
            context.audience_id(),
            &approval.app,
        )
        .map_err(|_| LocalStoreError::Corrupt)?
        .as_str()
        .to_owned();
        let organization = context.organization_id().as_str();
        let audience = context.audience_id().as_str();
        self.file.commit_issue(
            IssueCredentialRequest {
                purpose: CredentialIssuePurpose::Product,
                request_id: approval.request_id,
                issuer_principal_id: context.principal_id().as_str().into(),
                credential_id: approval.credential_id.as_str().into(),
                principal: PrincipalInputDto {
                    id: principal.clone(),
                    kind: PrincipalKindDto::Integration,
                    display_name: None,
                },
                membership: MembershipInputDto {
                    id: principal.clone(),
                    principal_id: principal,
                    organization_id: organization.into(),
                    role: MembershipRoleDto::Member,
                    state: MembershipStateDto::Active,
                },
                audience_id: audience.into(),
                issued_at: now,
                expires_at: Some(approval.expires_at),
                // Only identity is provisioned in this slice; scoped operations
                // are the consent record, not generic conversation grants.
                grants: vec![CredentialGrantDto {
                    action: "app.identity".into(),
                    resource: ResourceDto {
                        organization_id: organization.into(),
                        id: audience.into(),
                    },
                }],
            },
            IssuePath::AppIssue,
            super::IssueAdmission::App(AppIssueCommit {
                clock,
                approval_deadline: [session.expires_at(), snapshot.credential.expires_at()]
                    .into_iter()
                    .flatten()
                    .min(),
                scope: StoredAppScope {
                    app_id: approval.app.as_str().into(),
                    operations: approval
                        .rights
                        .iter()
                        .map(|right| right.as_str().to_owned())
                        .collect(),
                },
                observed_revision: snapshot.revision,
            }),
            self.file.waited_slot().await?,
        )
    }

    /// Read a current app binding from the same snapshot as its issued scope and
    /// receipt. This is secret-free registry inspection, not session admission.
    pub fn app_binding(
        &self,
        id: &CredentialId,
        now: u64,
    ) -> Result<AppCredentialBinding, AccessError> {
        let standings = self.file.current_standings();
        self.file.with_published_registry(|registry| {
            let stored = registry
                .credentials
                .iter()
                .find(|entry| entry.metadata.id == id.as_str())
                .ok_or(AccessError::InvalidCredential)?;
            let snapshot = access_snapshot(registry, stored, standings.as_deref())?;
            let binding = approved_app_binding(registry, stored, &snapshot)?;
            if snapshot.credential.revoked_at().is_some() {
                return Err(AccessError::CredentialRevoked);
            }
            if snapshot
                .credential
                .expires_at()
                .is_some_and(|expiry| now >= expiry)
            {
                return Err(AccessError::CredentialExpired);
            }
            if !snapshot.credential.is_valid_at(now) {
                return Err(AccessError::InvalidCredential);
            }
            if !snapshot.membership.is_active() {
                return Err(AccessError::InactiveMembership);
            }
            Ok(binding)
        })
    }
}

impl AppCredentials for AppStore {
    fn verify_app<'a>(
        &'a self,
        evidence: &'a CredentialEvidence,
        audience: &'a AudienceId,
    ) -> PortFuture<'a, AppCredentialSnapshot> {
        Box::pin(async move {
            let (credential_id, secret) = parse_token(evidence.expose_bytes())?;
            self.file.with_published_registry(|registry| {
                let stored = registry
                    .credentials
                    .iter()
                    .find(|entry| entry.metadata.id == credential_id)
                    .ok_or(AccessError::InvalidCredential)?;
                if stored.metadata.audience_id != audience.as_str()
                    || stored.metadata.revoked_at.is_some()
                {
                    return Err(AccessError::InvalidCredential);
                }
                let StoredProof::App(AppProof::AppBearer { verifier, .. }) = &stored.verifier
                else {
                    return Err(AccessError::InvalidCredential);
                };
                check_secret(verifier, &secret)?;
                scoped_snapshot(registry, stored, self.file.current_standings().as_deref())
            })
        })
    }

    fn read_app<'a>(&'a self, id: &'a CredentialId) -> PortFuture<'a, AppCredentialSnapshot> {
        Box::pin(async move {
            self.file.with_published_registry(|registry| {
                let stored = registry
                    .credentials
                    .iter()
                    .find(|entry| entry.metadata.id == id.as_str())
                    .ok_or(AccessError::InvalidCredential)?;
                scoped_snapshot(registry, stored, self.file.current_standings().as_deref())
            })
        })
    }

    fn live_app<'a>(
        &'a self,
        organization: &'a OrganizationId,
        principal: &'a PrincipalId,
        now: u64,
    ) -> PortFuture<'a, Option<AppCredentialSnapshot>> {
        Box::pin(async move {
            let standings = self.file.current_standings();
            self.file.with_published_registry(|registry| {
                live_snapshot(registry, organization, principal, now, standings.as_deref())
            })
        })
    }
}

impl AppReaches for AppStore {
    fn reach(
        &self,
        organization: &OrganizationId,
        principal: &PrincipalId,
        now: u64,
    ) -> Result<Option<AppReach>, AccessError> {
        let standings = self.file.current_standings();
        self.file.with_published_registry(|registry| {
            let Some((_, binding)) =
                live_parts(registry, organization, principal, now, standings.as_deref())?
            else {
                return Ok(None);
            };
            Ok(Some(AppReach {
                app: binding.app().clone(),
                acts_for: binding.person().clone(),
                rights: binding.rights().clone(),
            }))
        })
    }
}

fn live_parts(
    registry: &Registry,
    organization: &OrganizationId,
    principal: &PrincipalId,
    now: u64,
    standings: Option<&dyn nessa_auth::application::ports::PersonStandings>,
) -> Result<Option<(AccessSnapshot, AppCredentialBinding)>, AccessError> {
    let live = registry.credentials.iter().rev().find(|entry| {
        let held = &entry.metadata;
        held.principal_id == principal.as_str()
            && held.revoked_at.is_none()
            && held.expires_at.is_none_or(|expires| now < expires)
            && matches!(entry.verifier, StoredProof::App(_))
    });
    let Some(stored) = live else {
        return Ok(None);
    };
    let access = access_snapshot(registry, stored, standings)?;
    let binding = approved_app_binding(registry, stored, &access)?;
    let current = access.credential.organization_id() == organization
        && access.credential.is_valid_at(now)
        && access.membership.is_active()
        && access.standing == nessa_auth::application::ports::PersonStanding::Active;
    Ok(current.then_some((access, binding)))
}

fn live_snapshot(
    registry: &Registry,
    organization: &OrganizationId,
    principal: &PrincipalId,
    now: u64,
    standings: Option<&dyn nessa_auth::application::ports::PersonStandings>,
) -> Result<Option<AppCredentialSnapshot>, AccessError> {
    Ok(
        live_parts(registry, organization, principal, now, standings)?.map(|(access, binding)| {
            nessa_auth::for_stores::app_credential_snapshot(access, binding)
        }),
    )
}

fn scoped_snapshot(
    registry: &Registry,
    stored: &StoredCredential,
    standings: Option<&dyn nessa_auth::application::ports::PersonStandings>,
) -> Result<AppCredentialSnapshot, AccessError> {
    let access = access_snapshot(registry, stored, standings)?;
    let binding = approved_app_binding(registry, stored, &access)?;
    Ok(nessa_auth::for_stores::app_credential_snapshot(
        access, binding,
    ))
}

/// The owner's own principal.
fn owner_principal(registry: &Registry) -> Result<PrincipalId, AccessError> {
    let owner_membership_id = registry
        .owner_membership_id
        .as_deref()
        .ok_or(AccessError::Unavailable)?;
    let owner = registry
        .memberships
        .iter()
        .find(|member| member.id == owner_membership_id)
        .ok_or(AccessError::Unavailable)?;
    PrincipalId::new(&owner.principal_id).map_err(|_| AccessError::Unavailable)
}

fn catalogue_person(registry: &Registry) -> Result<PrincipalId, AccessError> {
    let member = catalogue_membership(registry).map_err(|_| AccessError::Unavailable)?;
    PrincipalId::new(&member.principal_id).map_err(|_| AccessError::Unavailable)
}

/// The owner's desktop window membership: the active panel surface in the
/// owner's organization, when one is provisioned.
fn owner_panel(registry: &Registry) -> Option<&MembershipInputDto> {
    let owner_membership_id = registry.owner_membership_id.as_deref()?;
    let owner = registry
        .memberships
        .iter()
        .find(|member| member.id == owner_membership_id)?;
    registry.memberships.iter().find(|member| {
        member.principal_id == super::PANEL_PRINCIPAL
            && member.organization_id == owner.organization_id
            && member.state == MembershipStateDto::Active
    })
}

/// Registration is stable across credentials and scoped to this owner and
/// deployment. A length-prefixed tuple keeps the derived ID bounded and
/// separates its fields without imposing syntax on the opaque IDs.
fn app_principal(
    owner: &PrincipalId,
    organization: &OrganizationId,
    audience: &AudienceId,
    app: &ExtensionAppId,
) -> Result<PrincipalId, DomainError> {
    let mut hash = Sha256::new();
    hash.update(b"nessa.app-principal.v1");
    for part in [
        owner.as_str(),
        organization.as_str(),
        audience.as_str(),
        app.as_str(),
    ] {
        hash.update((part.len() as u64).to_be_bytes());
        hash.update(part.as_bytes());
    }
    PrincipalId::new(format!(
        "{}{}",
        nessa_auth::application::app_credential::APP_PRINCIPAL_PREFIX,
        URL_SAFE_NO_PAD.encode(hash.finalize())
    ))
}

/// An existing subject must have retained approvals from this same
/// registration. Its name alone does not make a legacy subject an app.
pub(super) fn check_app_registration(
    registry: &Registry,
    request: &IssueCredentialRequest,
    scope: &StoredAppScope,
) -> Result<(), LocalStoreError> {
    if !registry
        .principals
        .iter()
        .any(|p| p.id == request.principal.id)
    {
        return Ok(());
    }
    let mut previous = registry
        .credentials
        .iter()
        .filter(|stored| stored.metadata.principal_id == request.principal.id)
        .peekable();
    if previous.peek().is_none() {
        return Err(LocalStoreError::Conflict);
    }
    for stored in previous {
        if !matches!(stored.verifier, StoredProof::App(_)) {
            return Err(LocalStoreError::Conflict);
        }
        let snapshot =
            access_snapshot(registry, stored, None).map_err(|_| LocalStoreError::Corrupt)?;
        let binding = approved_app_binding(registry, stored, &snapshot)
            .map_err(|_| LocalStoreError::Corrupt)?;
        if binding.app().as_str() != scope.app_id
            || snapshot.credential.organization_id().as_str() != request.membership.organization_id
            || snapshot.credential.audience_id().as_str() != request.audience_id
        {
            return Err(LocalStoreError::Conflict);
        }
    }
    Ok(())
}

pub(super) fn approved_app_binding(
    registry: &Registry,
    stored: &StoredCredential,
    snapshot: &AccessSnapshot,
) -> Result<AppCredentialBinding, AccessError> {
    let StoredProof::App(AppProof::AppBearer { scope, .. }) = &stored.verifier else {
        return Err(AccessError::InvalidCredential);
    };
    let owner_membership_id = registry
        .owner_membership_id
        .as_deref()
        .ok_or(AccessError::Unavailable)?;
    let owner = registry
        .memberships
        .iter()
        .find(|member| member.id == owner_membership_id)
        .ok_or(AccessError::Unavailable)?;
    let credential = &snapshot.credential;
    let app = ExtensionAppId::new(&scope.app_id).map_err(|_| AccessError::Unavailable)?;
    let request_id = snapshot
        .origin
        .correlation()
        .ok_or(AccessError::Unavailable)?;
    let mut receipts = registry
        .issue_receipts
        .iter()
        .filter(|r| r.credential_id == credential.id().as_str());
    let receipt = receipts.next().ok_or(AccessError::Unavailable)?;
    // The owner approved it, at their own credential or at their desktop
    // window (the panel surface in the owner's organization); nobody else.
    let approved_by_owner = receipt.issuer_principal_id == owner.principal_id
        || owner_panel(registry)
            .is_some_and(|panel| receipt.issuer_principal_id == panel.principal_id);
    if !approved_by_owner {
        return Err(AccessError::IdentityMismatch);
    }
    let approver =
        PrincipalId::new(&receipt.issuer_principal_id).map_err(|_| AccessError::Unavailable)?;
    let principal = registry
        .principals
        .iter()
        .find(|p| p.id == credential.principal_id().as_str())
        .ok_or(AccessError::Unavailable)?;
    let member = registry
        .memberships
        .iter()
        .find(|m| m.id == snapshot.membership.id().as_str())
        .ok_or(AccessError::Unavailable)?;
    let owner_principal =
        PrincipalId::new(&owner.principal_id).map_err(|_| AccessError::Unavailable)?;
    let expected_principal = app_principal(
        &owner_principal,
        credential.organization_id(),
        credential.audience_id(),
        &app,
    )
    .map_err(|_| AccessError::Unavailable)?;
    if credential.principal_id() != &expected_principal
        || member.id != expected_principal.as_str()
        || receipts.next().is_some()
        || receipt.issuer_principal_id != approver.as_str()
        || receipt.request_id != request_id
        || owner.organization_id != credential.organization_id().as_str()
        || principal.kind != PrincipalKindDto::Integration
        || member.role != MembershipRoleDto::Member
        || credential.expires_at().is_none()
    {
        return Err(AccessError::IdentityMismatch);
    }
    let approved_request = IssueCredentialRequest {
        purpose: CredentialIssuePurpose::Product,
        request_id: request_id.into(),
        issuer_principal_id: approver.as_str().into(),
        credential_id: credential.id().as_str().into(),
        principal: principal.clone(),
        membership: member.clone(),
        audience_id: credential.audience_id().as_str().into(),
        issued_at: credential.issued_at(),
        expires_at: credential.expires_at(),
        grants: stored.metadata.grants.clone(),
    };
    if issue_fingerprint(&approved_request, Some(scope))
        .ok()
        .as_deref()
        != Some(&receipt.fingerprint)
    {
        return Err(AccessError::IdentityMismatch);
    }
    let approved = ApprovedAppIssue {
        app,
        rights: nessa_auth::for_stores::restore_app_rights(&scope.operations),
        organization: credential.organization_id().clone(),
        audience: credential.audience_id().clone(),
        subject: credential.principal_id().clone(),
        approving_owner: approver,
        person: catalogue_person(registry)?,
        origin: snapshot.origin.clone(),
    };
    AppCredentialBinding::lookup(snapshot, Some(&approved))
}

#[cfg(test)]
mod tests {
    use super::super::{
        tests::{bootstrap, open_store, ready},
        RevokeCredentialRequest,
    };
    use super::*;
    use crate::cedar::CedarPolicyEvaluator;
    use nessa_auth::application::app_credential::AppRights;
    use nessa_auth::application::dto::{RevocationCauseDto, SupersessionDto, TransitionCauseDto};
    use nessa_auth::application::group_admin::GroupClosureReader;
    use nessa_auth::application::{
        ports::{
            PersonStanding, PersonStandings, PortFuture, SessionEvidence, SessionVerifier,
            VerifiedSessionCredential,
        },
        session::{
            AdmitAppCall, AdmitAppUsage, AppCallAsk, AppCallFacts, AppUsage,
            AuthenticateAppSession, AuthenticateSession, ReadCurrentAppSession, ResumeSession,
        },
    };
    use nessa_auth::{
        application::ports::AccessReader,
        domain::{AudienceId, AuthContext, IssuanceCause},
    };
    use nessa_types::app_rights::{
        AppMethodRight, AppRightAccess as Access, AppRightGroup as Group, AppRightReach as Reach,
        PluginRight,
    };
    use std::{
        fs,
        sync::{
            atomic::{AtomicU64, Ordering},
            Arc, Mutex,
        },
    };

    fn app_store(store: &crate::local::SignInStore) -> AppStore {
        AppStore::new(Arc::clone(store.file()))
    }

    struct Time(u64);
    impl Clock for Time {
        fn unix_milliseconds(&self) -> u64 {
            self.0 * 1000
        }
    }

    struct OpaqueProof(CredentialId);
    impl SessionVerifier for OpaqueProof {
        fn verify_session<'a>(
            &'a self,
            _: &'a SessionEvidence,
            _: &'a AudienceId,
        ) -> PortFuture<'a, VerifiedSessionCredential> {
            Box::pin(async {
                Ok(VerifiedSessionCredential {
                    credential_id: self.0.clone(),
                })
            })
        }
    }

    fn request(id: &str, app: &str, capability: PluginRight) -> IssueAppCredential {
        IssueAppCredential {
            request_id: format!("register-{id}"),
            credential_id: CredentialId::new(id).unwrap(),
            app: ExtensionAppId::new(app).unwrap(),
            rights: AppRights::new(capability, &[]),
            expires_at: 180,
        }
    }

    /// The desktop window is the owner's own surface: Settings issues an
    /// installed app its credential from there. Another admin surface may
    /// not, and the binding names who approved it.
    #[test]
    fn the_owners_desktop_window_issues_and_no_other_surface_does() {
        let root = tempfile::tempdir().unwrap();
        let store = open_store(root.path().join("auth/credentials.v1.json")).unwrap();
        let owner_proof = store.bootstrap(bootstrap()).unwrap().evidence;
        let policy = CedarPolicyEvaluator::new().unwrap();
        let audience = AudienceId::new("gateway-1").unwrap();
        let clock = Time(110);
        let surface = |name: &str, id: &str| {
            let IssueCredentialOutcome::Issued { evidence, .. } = store
                .provision_surface(
                    name,
                    format!("request-{id}"),
                    id.into(),
                    vec![
                        "machines.read".into(),
                        "agents.read".into(),
                        "plugins.manage".into(),
                    ],
                    100,
                    None,
                )
                .unwrap()
            else {
                panic!("new surface credential")
            };
            let auth = AuthenticateSession {
                policy: &policy,
                verifier: &store,
                access: &store,
                clock: &clock,
            };
            ready(auth.execute(&evidence, &audience)).unwrap()
        };
        let panel = surface("nessa-panel", "panel-one");
        let other = surface("helper", "helper-one");
        assert!(matches!(
            ready(app_store(&store).issue_app(
                &other,
                request("app-from-helper", "notes", PluginRight::SessionsRead),
                &clock,
                &policy,
            )),
            Err(LocalStoreError::Conflict)
        ));
        let IssueCredentialOutcome::Issued { evidence, .. } = ready(app_store(&store).issue_app(
            &panel,
            request("app-from-panel", "notes", PluginRight::SessionsRead),
            &clock,
            &policy,
        ))
        .unwrap() else {
            panic!("the panel issues once")
        };
        let acts_for = |app: &nessa_auth::application::session::ScopedAppSession| {
            let context = app.app_identity().context();
            app_store(&store)
                .reach(context.organization_id(), context.principal_id(), 120)
                .unwrap()
                .unwrap()
                .acts_for
        };
        let app = ready(
            AuthenticateAppSession {
                credentials: &app_store(&store),
                clock: &clock,
                policy: &policy,
            }
            .execute(&evidence, &audience),
        )
        .unwrap();
        assert_eq!(app.binding().app().as_str(), "notes");
        assert_eq!(
            &acts_for(&app),
            panel.context().principal_id(),
            "APPCHATS-002: it reaches the chats of the window that opened it"
        );
        // The app is the owner's whichever of the owner's surfaces approved
        // it: issued again from the owner's own credential, it is the same
        // app, so its conversations stay its own.
        let owner = ready(
            AuthenticateSession {
                policy: &policy,
                verifier: &store,
                access: &store,
                clock: &clock,
            }
            .execute(&owner_proof, &audience),
        )
        .unwrap();
        let IssueCredentialOutcome::Issued { evidence, .. } = ready(app_store(&store).issue_app(
            &owner,
            request("app-from-owner", "notes", PluginRight::SessionsRead),
            &clock,
            &policy,
        ))
        .unwrap() else {
            panic!("the owner issues once")
        };
        let again = ready(
            AuthenticateAppSession {
                credentials: &app_store(&store),
                clock: &clock,
                policy: &policy,
            }
            .execute(&evidence, &audience),
        )
        .unwrap();
        assert_eq!(
            again.app_identity().context().principal_id(),
            app.app_identity().context().principal_id()
        );
        assert_eq!(
            &acts_for(&again),
            panel.context().principal_id(),
            "PLUGIN-021: it acts for the same person whichever sign-in approved it"
        );
    }

    #[test]
    fn app_issue_reopens_and_revokes_without_product_entry() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("auth/credentials.v1.json");
        let store = open_store(&path).unwrap();
        let bootstrap = store.bootstrap(bootstrap()).unwrap();
        let policy = CedarPolicyEvaluator::new().unwrap();
        let audience = AudienceId::new("gateway-1").unwrap();
        let clock = Time(110);
        let auth = AuthenticateSession {
            policy: &policy,
            verifier: &store,
            access: &store,
            clock: &clock,
        };
        let owner = ready(auth.execute(&bootstrap.evidence, &audience)).unwrap();
        assert!(owner.context().app_namespace().is_default());
        let app_a = CredentialId::new("app-credential-a").unwrap();
        let app_b = CredentialId::new("app-credential-b").unwrap();
        let issued = ready(app_store(&store).issue_app(
            &owner,
            request(app_a.as_str(), "calendar", PluginRight::RecordsRead),
            &clock,
            &policy,
        ))
        .unwrap();
        let IssueCredentialOutcome::Issued {
            metadata,
            evidence,
            transitions,
        } = issued
        else {
            panic!("first approval records a secret once");
        };
        assert_eq!(metadata.issued_at, 110);
        assert!(matches!(
            ready(auth.execute(&evidence, &audience)),
            Err(AccessError::InvalidCredential)
        ));
        let app_snapshot = ready(store.read(&app_a)).unwrap();
        assert_eq!(app_snapshot.origin.cause(), IssuanceCause::AppIssue);
        assert_ne!(app_snapshot.origin.cause(), IssuanceCause::WebhookIssue);
        let [marker] = app_snapshot.credential.grants() else {
            panic!("app identity has one marker, not Product grants");
        };
        assert_eq!(marker.action().as_str(), "app.identity");
        assert!(!crate::local::DeviceStore::new(Arc::clone(store.file()))
            .active_device_credential_ids(&audience)
            .unwrap()
            .contains(&app_a));
        let resume = ResumeSession {
            policy: &policy,
            verifier: &OpaqueProof(app_a.clone()),
            access: &store,
            clock: &clock,
        };
        let opaque = SessionEvidence::new(b"synthetic-browser-proof".to_vec()).unwrap();
        assert!(matches!(
            ready(resume.execute(&opaque, &audience)),
            Err(AccessError::Denied)
        ));
        ready(app_store(&store).issue_app(
            &owner,
            request(app_b.as_str(), "notes", PluginRight::RecordsChange),
            &clock,
            &policy,
        ))
        .unwrap();
        drop(store);

        let store = open_store(&path).unwrap();
        let reopen_time = Time(120);
        let reopen_auth = AuthenticateSession {
            policy: &policy,
            verifier: &store,
            access: &store,
            clock: &reopen_time,
        };
        let owner = ready(reopen_auth.execute(&bootstrap.evidence, &audience)).unwrap();
        let before_replay = fs::read(&path).unwrap();
        let replay = ready(app_store(&store).issue_app(
            &owner,
            request(app_a.as_str(), "calendar", PluginRight::RecordsRead),
            &reopen_time,
            &policy,
        ))
        .unwrap();
        let IssueCredentialOutcome::ExistingSecretUnavailable {
            metadata: repeated_metadata,
            transitions: repeated_transitions,
        } = replay
        else {
            panic!("the reopened registry returns the existing outcome without another secret");
        };
        assert_eq!(repeated_metadata, metadata);
        assert_eq!(repeated_transitions, transitions);
        for (app, operation) in [
            ("calendar", PluginRight::RecordsChange),
            ("notes", PluginRight::RecordsRead),
        ] {
            assert!(matches!(
                ready(app_store(&store).issue_app(
                    &owner,
                    request(app_a.as_str(), app, operation),
                    &reopen_time,
                    &policy
                )),
                Err(LocalStoreError::Conflict)
            ));
        }
        assert_eq!(fs::read(&path).unwrap(), before_replay);
        let binding = app_store(&store).app_binding(&app_a, 120).unwrap();
        assert_eq!(binding.app().as_str(), "calendar");
        assert_eq!(
            binding.rights().iter().collect::<Vec<_>>(),
            [PluginRight::RecordsRead]
        );
        assert_eq!(
            app_store(&store)
                .app_binding(&app_b, 120)
                .unwrap()
                .app()
                .as_str(),
            "notes"
        );
        assert!(matches!(
            app_store(&store).app_binding(&app_b, 180),
            Err(AccessError::CredentialExpired)
        ));
        assert!(matches!(
            app_store(&store).app_binding(owner.context().credential_id(), 120),
            Err(AccessError::InvalidCredential)
        ));
        store
            .revoke_sync(RevokeCredentialRequest {
                request_id: "revoke-calendar".into(),
                issuer_principal_id: owner.context().principal_id().as_str().into(),
                credential_id: app_a.as_str().into(),
                revoked_at: 130,
            })
            .unwrap();
        assert!(matches!(
            app_store(&store).app_binding(&app_a, 130),
            Err(AccessError::CredentialRevoked)
        ));
        assert!(app_store(&store).app_binding(&app_b, 130).is_ok());
        let auth = AuthenticateSession {
            policy: &policy,
            verifier: &store,
            access: &store,
            clock: &Time(130),
        };
        assert!(ready(auth.execute(&bootstrap.evidence, &audience))
            .unwrap()
            .context()
            .app_namespace()
            .is_default());
        drop(store);
        let reopened = open_store(&path).unwrap();
        assert!(matches!(
            app_store(&reopened).app_binding(&app_a, 130),
            Err(AccessError::CredentialRevoked)
        ));
    }

    #[test]
    fn spec_appright_005_a_credential_kept_under_names_that_are_no_rights_admits_nothing() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("auth/credentials.v1.json");
        let store = open_store(&path).unwrap();
        let bootstrap = store.bootstrap(bootstrap()).unwrap();
        let policy = CedarPolicyEvaluator::new().unwrap();
        let audience = AudienceId::new("gateway-1").unwrap();
        let clock = Time(110);
        let owner = ready(
            AuthenticateSession {
                policy: &policy,
                verifier: &store,
                access: &store,
                clock: &clock,
            }
            .execute(&bootstrap.evidence, &audience),
        )
        .unwrap();
        let IssueCredentialOutcome::Issued { evidence, .. } = ready(app_store(&store).issue_app(
            &owner,
            request("app-old", "notes", PluginRight::SessionsRead),
            &clock,
            &policy,
        ))
        .unwrap() else {
            panic!("one new app credential")
        };
        drop(store);
        let mut kept: Registry = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let stored = kept.credentials.last_mut().unwrap();
        let StoredProof::App(AppProof::AppBearer { scope, .. }) = &mut stored.verifier else {
            panic!("the app's credential is the newest");
        };
        assert_eq!(scope.operations, ["sessions.read"]);
        scope.operations = vec!["list".into(), "send".into()];
        let receipt = kept.issue_receipts.last_mut().unwrap();
        assert_eq!(receipt.credential_id, stored.metadata.id);
        let of = |id: &str| kept.principals.iter().find(|held| held.id == id).unwrap();
        let principal = of(&stored.metadata.principal_id).clone();
        let membership = kept
            .memberships
            .iter()
            .find(|member| member.principal_id == principal.id)
            .unwrap()
            .clone();
        receipt.fingerprint = issue_fingerprint(
            &IssueCredentialRequest {
                purpose: CredentialIssuePurpose::Product,
                request_id: receipt.request_id.clone(),
                issuer_principal_id: receipt.issuer_principal_id.clone(),
                credential_id: receipt.credential_id.clone(),
                principal,
                membership,
                audience_id: stored.metadata.audience_id.clone(),
                issued_at: stored.metadata.issued_at,
                expires_at: stored.metadata.expires_at,
                grants: stored.metadata.grants.clone(),
            },
            Some(scope),
        )
        .unwrap();
        fs::write(&path, serde_json::to_vec(&kept).unwrap()).unwrap();

        let store = open_store(&path).unwrap();
        let session = ready(
            AuthenticateAppSession {
                credentials: &app_store(&store),
                clock: &clock,
                policy: &policy,
            }
            .execute(&evidence, &audience),
        )
        .unwrap();
        assert_eq!(session.binding().rights().iter().count(), 0);
        assert!(matches!(
            ready(
                AdmitAppCall {
                    credentials: &app_store(&store),
                    clock: &clock,
                    policy: &policy,
                }
                .execute(
                    &session,
                    AppCallFacts {
                        method: "sessions.list",
                        grant: "sessions.read",
                        right: AppMethodRight {
                            group: Group::Sessions,
                            access: Access::Read,
                            reach: Reach::Own,
                        },
                        reach: Reach::Own,
                        asks: &[],
                    },
                )
            ),
            Err(AccessError::Denied)
        ));
    }

    #[test]
    fn policy_admits_an_app_only_the_methods_its_rights_name() {
        let root = tempfile::tempdir().unwrap();
        let store = open_store(root.path().join("auth/credentials.v1.json")).unwrap();
        let bootstrap = store.bootstrap(bootstrap()).unwrap();
        let policy = CedarPolicyEvaluator::new().unwrap();
        let audience = AudienceId::new("gateway-1").unwrap();
        let clock = Time(110);
        let owner = ready(
            AuthenticateSession {
                policy: &policy,
                verifier: &store,
                access: &store,
                clock: &clock,
            }
            .execute(&bootstrap.evidence, &audience),
        )
        .unwrap();
        let mut approval = request("app-call", "notes", PluginRight::SessionsRead);
        approval.rights = AppRights::new(
            PluginRight::SessionsRead,
            &[PluginRight::WindowChange, PluginRight::IssuesChange],
        );
        let IssueCredentialOutcome::Issued { evidence, .. } =
            ready(app_store(&store).issue_app(&owner, approval, &clock, &policy)).unwrap()
        else {
            panic!("one new app credential")
        };
        let session = ready(
            AuthenticateAppSession {
                credentials: &app_store(&store),
                clock: &clock,
                policy: &policy,
            }
            .execute(&evidence, &audience),
        )
        .unwrap();
        let admit = AdmitAppCall {
            credentials: &app_store(&store),
            clock: &clock,
            policy: &policy,
        };
        let call = |method, group, access, reach, asks: &[AppCallAsk]| {
            ready(admit.execute(
                &session,
                AppCallFacts {
                    method,
                    grant: "sessions.change",
                    right: AppMethodRight {
                        group,
                        access,
                        reach: Reach::Own,
                    },
                    reach,
                    asks,
                },
            ))
        };
        for (method, group, access) in [
            ("sessions.list", Group::Sessions, Access::Read),
            ("issues.list", Group::Issues, Access::Read),
            ("issues.create", Group::Issues, Access::Change),
            ("window.show", Group::Window, Access::Change),
        ] {
            assert!(
                call(method, group, access, Reach::Own, &[]).is_ok(),
                "{method}"
            );
            assert!(
                matches!(
                    call(method, group, access, Reach::Everywhere, &[]),
                    Err(AccessError::Denied)
                ),
                "{method} everywhere"
            );
        }
        for (method, group, access) in [
            ("sessions.send", Group::Sessions, Access::Change),
            ("artifacts.create", Group::Artifacts, Access::Change),
            ("records.get", Group::Records, Access::Read),
        ] {
            assert!(
                matches!(
                    call(method, group, access, Reach::Own, &[]),
                    Err(AccessError::Denied)
                ),
                "{method}"
            );
        }
        for ask in [
            AppCallAsk::LinkedFiles,
            AppCallAsk::FullAccess,
            AppCallAsk::StartLead,
            AppCallAsk::NamedChat,
            AppCallAsk::StartCall,
            AppCallAsk::DecisionsCall,
            AppCallAsk::Environment,
        ] {
            assert!(
                matches!(
                    call(
                        "issues.create",
                        Group::Issues,
                        Access::Change,
                        Reach::Own,
                        &[ask]
                    ),
                    Err(AccessError::Denied)
                ),
                "{ask:?}"
            );
        }
        // How much it already has is policy's too, asked by the credential
        // alone where the work takes effect: a 33rd at work waits for one of
        // 32 to settle, and a call that starts none is not held back.
        let usage = AdmitAppUsage {
            credentials: &app_store(&store),
            clock: &clock,
            policy: &policy,
        };
        let credential = session.context().credential_id().clone();
        let principal = session.context().principal_id().clone();
        assert!(nessa_auth::application::app_credential::is_app_principal(
            &principal
        ));
        let admits = |kept, busy, creates, starts_work| {
            ready(usage.execute(
                &principal,
                &credential,
                AppUsage {
                    kept,
                    busy,
                    creates,
                    starts_work,
                },
            ))
            .unwrap()
        };
        for (busy, starts_work, admitted) in [
            (31, true, true),
            (32, true, false),
            (90, true, false),
            (32, false, true),
        ] {
            assert_eq!(
                admits(10, busy, false, starts_work),
                admitted,
                "{busy} at work, starts work: {starts_work}"
            );
        }
        // It keeps at most 10000 conversations: the 10001st is refused.
        assert!(admits(9_999, 0, true, false));
        assert!(!admits(10_000, 0, true, false));
        // Its credential speaks only for its own principal.
        assert!(matches!(
            ready(usage.execute(
                &PrincipalId::new("owner").unwrap(),
                &credential,
                AppUsage {
                    kept: 0,
                    busy: 0,
                    creates: true,
                    starts_work: false,
                },
            )),
            Err(AccessError::IdentityMismatch)
        ));
        store
            .revoke_sync(RevokeCredentialRequest {
                request_id: "revoke-app-call".into(),
                issuer_principal_id: "owner".into(),
                credential_id: "app-call".into(),
                revoked_at: 111,
            })
            .unwrap();
        assert!(matches!(
            call(
                "sessions.list",
                Group::Sessions,
                Access::Read,
                Reach::Own,
                &[]
            ),
            Err(AccessError::CredentialRevoked)
        ));
        // A revoked credential is not asked about at all.
        assert!(matches!(
            ready(usage.execute(
                &principal,
                &credential,
                AppUsage {
                    kept: 0,
                    busy: 0,
                    creates: true,
                    starts_work: false,
                },
            )),
            Err(AccessError::CredentialRevoked)
        ));
    }

    #[test]
    fn app_session_uses_only_app_proof_and_current_registry_binding() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("auth/credentials.v1.json");
        let store = open_store(path).unwrap();
        let bootstrap = store.bootstrap(bootstrap()).unwrap();
        let policy = CedarPolicyEvaluator::new().unwrap();
        let audience = AudienceId::new("gateway-1").unwrap();
        let another_gateway = AudienceId::new("other-gateway").unwrap();
        let clock = Time(110);
        let ordinary = AuthenticateSession {
            policy: &policy,
            verifier: &store,
            access: &store,
            clock: &clock,
        };
        let app_auth = AuthenticateAppSession {
            credentials: &app_store(&store),
            clock: &clock,
            policy: &policy,
        };
        let owner = ready(ordinary.execute(&bootstrap.evidence, &audience)).unwrap();
        assert!(owner.context().app_namespace().is_default());
        assert!(matches!(
            ready(app_auth.execute(&bootstrap.evidence, &audience)),
            Err(AccessError::InvalidCredential)
        ));

        let mut apps = Vec::new();
        for (id, name, op) in [
            ("app-a", "calendar", PluginRight::SessionsRead),
            ("app-b", "notes", PluginRight::RecordsRead),
        ] {
            let IssueCredentialOutcome::Issued { evidence, .. } =
                ready(app_store(&store).issue_app(&owner, request(id, name, op), &clock, &policy))
                    .unwrap()
            else {
                panic!("one new app credential")
            };
            assert!(matches!(
                ready(ordinary.execute(&evidence, &audience)),
                Err(AccessError::InvalidCredential)
            ));
            assert!(matches!(
                ready(app_auth.execute(&evidence, &another_gateway)),
                Err(AccessError::InvalidCredential)
            ));
            let raw_id = CredentialEvidence::new(id.as_bytes().to_vec()).unwrap();
            assert!(matches!(
                ready(app_auth.execute(&raw_id, &audience)),
                Err(AccessError::InvalidCredential)
            ));
            let session = ready(app_auth.execute(&evidence, &audience)).unwrap();
            assert_eq!(session.context().app_namespace().as_str(), name);
            assert_eq!(session.context().credential_id().as_str(), id);
            assert_eq!(session.expires_at(), Some(180));
            apps.push(session);
        }
        assert_ne!(
            apps[0].context().principal_id(),
            apps[1].context().principal_id()
        );
        let current = ReadCurrentAppSession {
            credentials: &app_store(&store),
            clock: &Time(120),
        };
        for (session, expected) in apps
            .iter()
            .zip([PluginRight::SessionsRead, PluginRight::RecordsRead])
        {
            assert_eq!(
                ready(current.execute(session))
                    .unwrap()
                    .rights()
                    .iter()
                    .collect::<Vec<_>>(),
                [expected]
            );
        }
        store
            .revoke_sync(RevokeCredentialRequest {
                request_id: "revoke-calendar".into(),
                issuer_principal_id: owner.context().principal_id().as_str().into(),
                credential_id: apps[0].context().credential_id().as_str().into(),
                revoked_at: 120,
            })
            .unwrap();
        assert!(matches!(
            ready(current.execute(&apps[0])),
            Err(AccessError::CredentialRevoked)
        ));
        assert!(ready(current.execute(&apps[1])).is_ok());
        let expired = ReadCurrentAppSession {
            credentials: &app_store(&store),
            clock: &Time(180),
        };
        assert!(matches!(
            ready(expired.execute(&apps[1])),
            Err(AccessError::CredentialExpired)
        ));
    }

    #[test]
    fn app_registration_id_has_bounded_encoding_and_unambiguous_fields() {
        let audience = AudienceId::new("same-gateway").unwrap();
        let app = ExtensionAppId::new("calendar").unwrap();
        let other_audience = AudienceId::new("another-gateway").unwrap();
        let other_app = ExtensionAppId::new("notes").unwrap();
        let derive = |owner, org, audience, app| {
            app_principal(
                &PrincipalId::new(owner).unwrap(),
                &OrganizationId::new(org).unwrap(),
                audience,
                app,
            )
            .unwrap()
        };
        let first = derive("a", "bc", &audience, &app);
        assert_ne!(first, derive("ab", "c", &audience, &app));
        assert_ne!(first, derive("a", "bc", &other_audience, &app));
        assert_ne!(first, derive("a", "bc", &audience, &other_app));
        assert_eq!(first.as_str().len(), "app:".len() + 43);
    }

    #[test]
    fn app_reissue_keeps_registration_and_supersedes_the_earlier_credential() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("auth/credentials.v1.json");
        let store = open_store(&path).unwrap();
        let bootstrap = store.bootstrap(bootstrap()).unwrap();
        let policy = CedarPolicyEvaluator::new().unwrap();
        let audience = AudienceId::new("gateway-1").unwrap();
        let clock = Time(110);
        let owner = ready(
            AuthenticateSession {
                policy: &policy,
                verifier: &store,
                access: &store,
                clock: &clock,
            }
            .execute(&bootstrap.evidence, &audience),
        )
        .unwrap();

        let mut first_subject = None;
        for (id, operation) in [
            ("app-a", PluginRight::RecordsRead),
            ("app-b", PluginRight::RecordsChange),
        ] {
            let IssueCredentialOutcome::Issued {
                metadata,
                transitions,
                ..
            } = ready(app_store(&store).issue_app(
                &owner,
                request(id, "calendar", operation),
                &clock,
                &policy,
            ))
            .unwrap()
            else {
                panic!("each distinct credential has a fresh issue receipt")
            };
            assert_eq!(
                transitions[0].correlation.as_deref(),
                Some(format!("register-{id}").as_str())
            );
            assert_eq!(metadata.id, id);
            if let Some(first) = &first_subject {
                assert_eq!(&metadata.principal_id, first);
                // The same commit ends the earlier credential: an app holds one.
                assert!(transitions.iter().any(|transition| {
                    transition.credential_id == "app-a"
                        && transition.cause
                            == TransitionCauseDto::Revoked {
                                cause: RevocationCauseDto::Superseded {
                                    by: "app-b".into(),
                                    supersession: SupersessionDto::AppReissue,
                                },
                            }
                }));
            } else {
                first_subject = Some(metadata.principal_id);
            }
        }
        let mut ambiguous_retry = request("app-c", "calendar", PluginRight::RecordsRead);
        ambiguous_retry.request_id = "register-app-a".into();
        assert!(matches!(
            ready(app_store(&store).issue_app(&owner, ambiguous_retry, &clock, &policy)),
            Err(LocalStoreError::Conflict)
        ));
        // It stays ended after a restart, and the new one stays good.
        drop(store);
        let store = open_store(&path).unwrap();
        let first = CredentialId::new("app-a").unwrap();
        let second = CredentialId::new("app-b").unwrap();
        assert!(matches!(
            app_store(&store).app_binding(&first, 120),
            Err(AccessError::CredentialRevoked)
        ));
        let preserved = app_store(&store).app_binding(&second, 120).unwrap();
        assert_eq!(preserved.app().as_str(), "calendar");
        assert_eq!(
            preserved.rights().iter().collect::<Vec<_>>(),
            [PluginRight::RecordsChange]
        );
        let current_first = ready(store.read(&first)).unwrap();
        let current_second = ready(store.read(&second)).unwrap();
        assert_eq!(
            current_first.credential.principal_id(),
            current_second.credential.principal_id()
        );
    }

    #[test]
    fn spec_appright_007_an_app_loses_its_rights_while_its_owner_is_not_active() {
        struct Standing(Mutex<PersonStanding>, PrincipalId);
        impl PersonStandings for Standing {
            fn standing(&self, principal: &PrincipalId) -> (PersonStanding, Option<u64>) {
                assert_eq!(principal, &self.1);
                (*self.0.lock().unwrap(), Some(1))
            }
        }
        let root = tempfile::tempdir().unwrap();
        let store = open_store(root.path().join("auth/credentials.v1.json")).unwrap();
        let bootstrap = store.bootstrap(bootstrap()).unwrap();
        let policy = CedarPolicyEvaluator::new().unwrap();
        let audience = AudienceId::new("gateway-1").unwrap();
        let clock = Time(110);
        let owner = ready(
            AuthenticateSession {
                policy: &policy,
                verifier: &store,
                access: &store,
                clock: &clock,
            }
            .execute(&bootstrap.evidence, &audience),
        )
        .unwrap();
        let IssueCredentialOutcome::Issued {
            metadata, evidence, ..
        } = ready(app_store(&store).issue_app(
            &owner,
            request("app-a", "notes", PluginRight::UsageChangeEverywhere),
            &clock,
            &policy,
        ))
        .unwrap()
        else {
            panic!("issued once")
        };
        let app = PrincipalId::new(metadata.principal_id).unwrap();
        let session = ready(
            AuthenticateAppSession {
                credentials: &app_store(&store),
                clock: &clock,
                policy: &policy,
            }
            .execute(&evidence, &audience),
        )
        .unwrap();
        let admit = AdmitAppCall {
            credentials: &app_store(&store),
            clock: &clock,
            policy: &policy,
        };
        let organization = owner.context().organization_id().clone();
        assert_eq!(
            crate::local::GroupStore::new(Arc::clone(store.file()))
                .closure(&organization, &app)
                .unwrap_err(),
            AccessError::Denied,
            "an app is in no team, the whole organization's included"
        );
        assert!(!crate::local::GroupStore::new(Arc::clone(store.file()))
            .closure(&organization, owner.context().principal_id())
            .unwrap()
            .groups
            .is_empty());
        let standings = Arc::new(Standing(
            Mutex::new(PersonStanding::Active),
            owner.context().principal_id().clone(),
        ));
        store.set_person_standings(standings.clone());
        for (standing, reaches) in [
            (PersonStanding::Active, true),
            (PersonStanding::Suspended, false),
            (PersonStanding::Removed, false),
            (PersonStanding::Unlisted, false),
            (PersonStanding::Active, true),
        ] {
            *standings.0.lock().unwrap() = standing;
            let called = ready(admit.execute(
                &session,
                AppCallFacts {
                    method: "budgets.set",
                    grant: "usage.manage",
                    right: AppMethodRight {
                        group: Group::Usage,
                        access: Access::Change,
                        reach: Reach::Everywhere,
                    },
                    reach: Reach::Everywhere,
                    asks: &[],
                },
            ));
            assert_eq!(called.is_ok(), reaches, "{standing:?}");
            assert_eq!(
                app_store(&store)
                    .reach(&organization, &app, 120)
                    .unwrap()
                    .is_some(),
                reaches
            );
        }
    }

    #[test]
    fn spec_appchats_004_an_app_reaches_only_while_its_credential_is_live() {
        let root = tempfile::tempdir().unwrap();
        let store = open_store(root.path().join("auth/credentials.v1.json")).unwrap();
        let bootstrap = store.bootstrap(bootstrap()).unwrap();
        let policy = CedarPolicyEvaluator::new().unwrap();
        let audience = AudienceId::new("gateway-1").unwrap();
        let clock = Time(110);
        let owner = ready(
            AuthenticateSession {
                policy: &policy,
                verifier: &store,
                access: &store,
                clock: &clock,
            }
            .execute(&bootstrap.evidence, &audience),
        )
        .unwrap();
        let issue = |id: &str, capability| {
            let IssueCredentialOutcome::Issued { metadata, .. } =
                ready(app_store(&store).issue_app(
                    &owner,
                    request(id, "notes", capability),
                    &clock,
                    &policy,
                ))
                .unwrap()
            else {
                panic!("issued once")
            };
            PrincipalId::new(metadata.principal_id).unwrap()
        };
        let person = owner.context().principal_id().clone();
        let organization = owner.context().organization_id().clone();
        let app = issue("app-a", PluginRight::SessionsChangeEverywhere);
        let reach =
            |principal: &PrincipalId, at| app_store(&store).reach(&organization, principal, at);
        let held = reach(&app, 120).unwrap().unwrap();
        assert_eq!(held.app.as_str(), "notes");
        assert_eq!(held.acts_for, person);
        assert_eq!(
            held.rights.iter().collect::<Vec<_>>(),
            [PluginRight::SessionsChangeEverywhere]
        );
        assert_eq!(reach(&person, 120).unwrap(), None);
        assert_eq!(
            app_store(&store)
                .reach(&OrganizationId::new("elsewhere").unwrap(), &app, 120)
                .unwrap(),
            None
        );
        assert_eq!(reach(&app, 180).unwrap(), None, "expired");
        assert_eq!(issue("app-b", PluginRight::RecordsRead), app);
        assert_eq!(
            reach(&app, 120)
                .unwrap()
                .unwrap()
                .rights
                .iter()
                .collect::<Vec<_>>(),
            [PluginRight::RecordsRead],
            "issued again with less, it reaches less at once"
        );
        store
            .revoke_sync(RevokeCredentialRequest {
                request_id: "off".into(),
                issuer_principal_id: person.as_str().into(),
                credential_id: "app-b".into(),
                revoked_at: 121,
            })
            .unwrap();
        assert_eq!(reach(&app, 122).unwrap(), None);
    }

    #[test]
    fn app_issue_does_not_adopt_a_colliding_legacy_principal() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("auth/credentials.v1.json");
        let store = open_store(&path).unwrap();
        let bootstrap = store.bootstrap(bootstrap()).unwrap();
        let policy = CedarPolicyEvaluator::new().unwrap();
        let audience = AudienceId::new("gateway-1").unwrap();
        let clock = Time(110);
        let auth = AuthenticateSession {
            policy: &policy,
            verifier: &store,
            access: &store,
            clock: &clock,
        };
        let owner = ready(auth.execute(&bootstrap.evidence, &audience)).unwrap();
        let proposal = request("app-new", "calendar", PluginRight::RecordsRead);
        let context = owner.context();
        let collision = app_principal(
            context.principal_id(),
            context.organization_id(),
            &audience,
            &proposal.app,
        )
        .unwrap()
        .as_str()
        .to_owned();
        let organization = context.organization_id().as_str();
        let IssueCredentialOutcome::Issued { evidence, .. } = store
            .issue_sync(IssueCredentialRequest {
                purpose: CredentialIssuePurpose::Product,
                request_id: "ordinary-member".into(),
                issuer_principal_id: context.principal_id().as_str().into(),
                credential_id: "legacy-credential".into(),
                principal: PrincipalInputDto {
                    id: collision.clone(),
                    kind: PrincipalKindDto::Integration,
                    display_name: None,
                },
                membership: MembershipInputDto {
                    id: collision.clone(),
                    principal_id: collision,
                    organization_id: organization.into(),
                    role: MembershipRoleDto::Member,
                    state: MembershipStateDto::Active,
                },
                audience_id: audience.as_str().into(),
                issued_at: 105,
                expires_at: Some(180),
                grants: vec![CredentialGrantDto {
                    action: "machines.read".into(),
                    resource: ResourceDto {
                        organization_id: organization.into(),
                        id: audience.as_str().into(),
                    },
                }],
            })
            .unwrap()
        else {
            panic!("ordinary credential can use the synthetic colliding legacy name")
        };
        let before = fs::read(&path).unwrap();
        assert!(matches!(
            ready(app_store(&store).issue_app(&owner, proposal, &clock, &policy)),
            Err(LocalStoreError::Conflict)
        ));
        assert_eq!(fs::read(&path).unwrap(), before);
        assert!(ready(auth.execute(&evidence, &audience))
            .unwrap()
            .context()
            .app_namespace()
            .is_default());
    }

    struct BeforeCommit<'a> {
        cedar: &'a CedarPolicyEvaluator,
        advance: &'a (dyn Fn() + Sync),
    }

    impl PolicyEvaluator for BeforeCommit<'_> {
        fn evaluate(
            &self,
            context: &AuthContext,
            action: &Action,
            resource: &Resource,
            snapshot: &AccessSnapshot,
        ) -> Result<Decision, AccessError> {
            let decision = self.cedar.evaluate(context, action, resource, snapshot);
            assert_eq!(decision, Ok(Decision::Allow));
            (self.advance)();
            decision
        }
    }

    struct MovingTime(AtomicU64);
    impl Clock for MovingTime {
        fn unix_milliseconds(&self) -> u64 {
            self.0.load(Ordering::Relaxed) * 1000
        }
    }

    #[test]
    fn app_issue_does_not_commit_if_its_approval_snapshot_or_deadline_changes() {
        for revoke_owner in [true, false] {
            let root = tempfile::tempdir().unwrap();
            let path = root.path().join("auth/credentials.v1.json");
            let store = open_store(&path).unwrap();
            let bootstrap = store.bootstrap(bootstrap()).unwrap();
            let cedar = CedarPolicyEvaluator::new().unwrap();
            let audience = AudienceId::new("gateway-1").unwrap();
            let clock = MovingTime(AtomicU64::new(110));
            let owner = ready(
                AuthenticateSession {
                    policy: &cedar,
                    verifier: &store,
                    access: &store,
                    clock: &clock,
                }
                .execute(&bootstrap.evidence, &audience),
            )
            .unwrap();
            let before = fs::read(&path).unwrap();
            let advance = || {
                if revoke_owner {
                    store
                        .revoke_sync(RevokeCredentialRequest {
                            request_id: "revoke-owner".into(),
                            issuer_principal_id: owner.context().principal_id().as_str().into(),
                            credential_id: owner.context().credential_id().as_str().into(),
                            revoked_at: 110,
                        })
                        .unwrap();
                } else {
                    clock.0.store(200, Ordering::Relaxed);
                }
            };
            let policy = BeforeCommit {
                cedar: &cedar,
                advance: &advance,
            };
            let mut approval = request("app-late", "notes", PluginRight::RecordsRead);
            // It is the approving session, not the proposed app credential,
            // that expires during this second case.
            approval.expires_at = 250;
            assert!(matches!(
                ready(app_store(&store).issue_app(&owner, approval, &clock, &policy)),
                Err(LocalStoreError::Conflict)
            ));
            assert!(matches!(
                app_store(&store).app_binding(&CredentialId::new("app-late").unwrap(), 110),
                Err(AccessError::InvalidCredential)
            ));
            if revoke_owner {
                let current = ready(store.read(owner.context().credential_id())).unwrap();
                assert_eq!(current.credential.revoked_at(), Some(110));
                assert_eq!(current.revision, owner.auth_revision() + 1);
            } else {
                assert_eq!(fs::read(&path).unwrap(), before);
            }
        }
    }

    #[test]
    fn app_owner_approval_failure_does_not_publish_a_credential() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("auth/credentials.v1.json");
        let store = open_store(path).unwrap();
        let bootstrap = store.bootstrap(bootstrap()).unwrap();
        let policy = CedarPolicyEvaluator::new().unwrap();
        let audience = AudienceId::new("gateway-1").unwrap();
        let clock = Time(110);
        let auth = AuthenticateSession {
            policy: &policy,
            verifier: &store,
            access: &store,
            clock: &clock,
        };
        let owner = ready(auth.execute(&bootstrap.evidence, &audience)).unwrap();
        let nonowner = store
            .provision_surface(
                "separate-surface",
                "provision".into(),
                "nonowner".into(),
                vec!["plugins.manage".into()],
                105,
                Some(200),
            )
            .unwrap();
        let IssueCredentialOutcome::Issued { evidence, .. } = nonowner else {
            panic!("new test surface")
        };
        let other = ready(auth.execute(&evidence, &audience)).unwrap();
        let before = std::fs::read(store.file.root.join(&store.file.path)).unwrap();
        assert!(matches!(
            ready(app_store(&store).issue_app(
                &other,
                request("app-new", "notes", PluginRight::RecordsRead),
                &clock,
                &policy
            )),
            Err(LocalStoreError::Conflict)
        ));
        store
            .file
            .fail_before_replace
            .store(true, Ordering::Release);
        assert!(matches!(
            ready(app_store(&store).issue_app(
                &owner,
                request("app-new", "notes", PluginRight::RecordsRead),
                &clock,
                &policy
            )),
            Err(LocalStoreError::Io(_))
        ));
        assert_eq!(
            std::fs::read(store.file.root.join(&store.file.path)).unwrap(),
            before
        );
        assert!(matches!(
            app_store(&store).app_binding(&CredentialId::new("app-new").unwrap(), 110),
            Err(AccessError::InvalidCredential)
        ));
    }

    #[test]
    fn plugin_follows_owner_role_changes() {
        let root = tempfile::tempdir().unwrap();
        let store = open_store(root.path().join("auth/credentials.v1.json")).unwrap();
        let bootstrap = store.bootstrap(bootstrap()).unwrap();
        let policy = CedarPolicyEvaluator::new().unwrap();
        let audience = AudienceId::new("gateway-1").unwrap();
        let clock = Time(110);
        let owner = ready(
            AuthenticateSession {
                policy: &policy,
                verifier: &store,
                access: &store,
                clock: &clock,
            }
            .execute(&bootstrap.evidence, &audience),
        )
        .unwrap();
        let IssueCredentialOutcome::Issued { evidence, .. } = ready(app_store(&store).issue_app(
            &owner,
            request("app-role", "notes", PluginRight::Everything),
            &clock,
            &policy,
        ))
        .unwrap() else {
            panic!("one new app credential")
        };
        let apps = app_store(&store);
        let enter = || {
            ready(
                AuthenticateAppSession {
                    credentials: &apps,
                    clock: &clock,
                    policy: &policy,
                }
                .execute(&evidence, &audience),
            )
        };
        let session = enter().unwrap();
        let admit = AdmitAppCall {
            credentials: &apps,
            clock: &clock,
            policy: &policy,
        };
        let budgets_set = AppCallFacts {
            method: "budgets.set",
            grant: "usage.manage",
            right: AppMethodRight {
                group: Group::Usage,
                access: Access::Change,
                reach: Reach::Everywhere,
            },
            reach: Reach::Everywhere,
            asks: &[],
        };
        let usage_summary = AppCallFacts {
            method: "usage.getSummary",
            grant: "usage.manage",
            right: AppMethodRight {
                group: Group::Usage,
                access: Access::Read,
                reach: Reach::Everywhere,
            },
            reach: Reach::Everywhere,
            asks: &[],
        };
        let sessions_list = AppCallFacts {
            method: "sessions.list",
            grant: "sessions.read",
            right: AppMethodRight {
                group: Group::Sessions,
                access: Access::Read,
                reach: Reach::Own,
            },
            reach: Reach::Own,
            asks: &[],
        };
        let set_owner_role = |role: MembershipRoleDto| {
            let mut slot = store.file.slot().unwrap();
            let current = slot.as_mut().unwrap();
            let owner_id = current.owner_membership_id.clone().unwrap();
            current
                .memberships
                .iter_mut()
                .find(|member| member.id == owner_id)
                .unwrap()
                .role = role;
            current.revision += 1;
            store.file.publish_snapshot(current.clone()).unwrap();
        };

        assert!(ready(admit.execute(&session, budgets_set)).is_ok());
        assert!(ready(admit.execute(&session, usage_summary)).is_ok());
        assert!(ready(admit.execute(&session, sessions_list)).is_ok());

        set_owner_role(MembershipRoleDto::Member);
        assert!(enter().is_ok());
        assert_eq!(
            ready(admit.execute(&session, budgets_set)),
            Err(AccessError::Denied)
        );
        assert_eq!(
            ready(admit.execute(&session, usage_summary)),
            Err(AccessError::Denied)
        );
        assert!(ready(admit.execute(&session, sessions_list)).is_ok());

        set_owner_role(MembershipRoleDto::Admin);
        assert!(enter().is_ok());
        assert!(ready(admit.execute(&session, budgets_set)).is_ok());
        assert!(ready(admit.execute(&session, usage_summary)).is_ok());
        assert!(ready(admit.execute(&session, sessions_list)).is_ok());
    }
}
