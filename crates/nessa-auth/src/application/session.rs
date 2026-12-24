//! Session entry verifies identity and asks the injected policy whether the
//! original issuance permits entry. Callers still authorize each operation against
//! fresh state and own invalidation/expiry handling for open connections.
mod app;
mod guest;
mod journal;
pub use app::{
    AdmitAppCall, AdmitAppUsage, AppCallAsk, AppCallFacts, AppUsage, AuthenticateAppSession,
    ReadCurrentAppSession, ScopedAppSession,
};
pub use guest::{
    EnterGuestSession, GuestCallFacts, GuestCallPolicy, GuestEntry, GuestRefusal, GuestSession,
    HeldGuests, GUEST_CREDENTIAL_PREFIX,
};
pub use journal::{
    AppRecordFacts, GuestRecordFacts, SessionEnd, SessionEvent, SessionJournal, SessionKind,
    SessionRecord, VisitorRecordFacts,
};

pub const VISITOR_CREDENTIAL_PREFIX: &str = "visitor:";

use super::ports::{
    AccessError, AccessReader, AccessSnapshot, Clock, CredentialEvidence, CredentialVerifier,
    Decision, PolicyEvaluator, SessionEvidence, SessionVerifier,
};
use crate::domain::{
    org_statement::{org_qualified, StatementBody, StatementRefusal, VerifiedStatement},
    Action, AudienceId, AuthContext, CredentialId, MembershipId, OrganizationId, PrincipalId,
    Resource, ResourceId,
};

/// A session's exclusive deadline, shared by every copy of one session.
///
/// A socket holds its session across many concurrent reads; `connection.refresh`
/// moves the deadline for all of them at once. Only [`RefreshSession`] sets
/// it, and only to the expiry of an identity token it just verified for the
/// same credential, so nothing outside this module can extend a session.
#[derive(Debug, Clone)]
pub struct SessionDeadline(Option<std::sync::Arc<std::sync::atomic::AtomicU64>>);

impl SessionDeadline {
    fn new(expires_at: Option<u64>) -> Self {
        Self(expires_at.map(|at| std::sync::Arc::new(std::sync::atomic::AtomicU64::new(at))))
    }
    fn get(&self) -> Option<u64> {
        self.0
            .as_ref()
            .map(|at| at.load(std::sync::atomic::Ordering::Acquire))
    }
    /// Move the deadline to `expires_at` when that is later, and answer the
    /// deadline now. It only moves later: an older token handed in after a
    /// newer one cannot shorten a deadline the newer token set, and the
    /// socket's expiry wait, asleep until that deadline, is never slept past.
    fn extend(&self, expires_at: u64) -> Option<u64> {
        self.0.as_ref().map(|at| {
            at.fetch_max(expires_at, std::sync::atomic::Ordering::AcqRel)
                .max(expires_at)
        })
    }
}

impl PartialEq for SessionDeadline {
    fn eq(&self, other: &Self) -> bool {
        self.get() == other.get()
    }
}
impl Eq for SessionDeadline {}

impl From<Option<u64>> for SessionDeadline {
    fn from(expires_at: Option<u64>) -> Self {
        Self::new(expires_at)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
/// Verified session identity plus the lifetime and state revision checked at entry.
/// This result grants no action and does not subscribe to future invalidations.
pub struct AuthenticatedSession {
    /// Stable verified identity selectors; no cached role or permission.
    context: AuthContext,
    /// Exclusive session expiration in Unix seconds, shared by every copy.
    expires_at: SessionDeadline,
    /// Committed revision checked during authentication, not a freshness guarantee.
    auth_revision: u64,
    kind: SessionKind,
}

impl AuthenticatedSession {
    /// Stable identity verified during authentication, without cached permissions.
    pub fn context(&self) -> &AuthContext {
        &self.context
    }

    /// Exclusive session deadline in Unix seconds; callers cannot extend it.
    /// Read it again after a wait: `connection.refresh` can move it.
    pub fn expires_at(&self) -> Option<u64> {
        self.expires_at.get()
    }

    /// Committed revision at authentication, used to reject older snapshots.
    pub fn auth_revision(&self) -> u64 {
        self.auth_revision
    }

    pub const fn kind(&self) -> SessionKind {
        self.kind
    }

    pub fn visitor(
        verified: &VerifiedStatement,
        organization: OrganizationId,
        audience_id: AudienceId,
        credential_id: CredentialId,
        view_revision: u64,
    ) -> Result<Self, StatementRefusal> {
        let statement = verified.statement();
        let StatementBody::VisitorSession { person, .. } = statement.body() else {
            return Err(StatementRefusal::WrongKind);
        };
        let qualified = org_qualified(statement.organization(), person.as_str())
            .ok_or(StatementRefusal::Malformed)?;
        let principal = PrincipalId::new(qualified).map_err(|_| StatementRefusal::Malformed)?;
        let membership =
            MembershipId::new(credential_id.as_str()).map_err(|_| StatementRefusal::Malformed)?;
        Ok(Self {
            context: AuthContext::new(
                principal,
                organization,
                membership,
                credential_id,
                audience_id,
            ),
            expires_at: Some(statement.until_ms().div_ceil(1000)).into(),
            auth_revision: view_revision,
            kind: SessionKind::Visitor,
        })
    }
}

/// Validate a session against one current committed snapshot, without granting
/// permission to perform an action. Shared by gateway liveness and authorization.
pub struct ReadCurrentSession<'a> {
    /// Current credential and membership state.
    pub access: &'a dyn AccessReader,
    /// Absolute expiry clock.
    pub clock: &'a dyn Clock,
}

impl ReadCurrentSession<'_> {
    /// Reject revoked, expired, inactive, mismatched, or stale identity state.
    pub async fn execute(
        &self,
        session: &AuthenticatedSession,
    ) -> Result<AccessSnapshot, AccessError> {
        let snapshot = self.access.read(session.context().credential_id()).await?;
        validate_current(session, &snapshot, self.clock)?;
        Ok(snapshot)
    }
}

/// Shared expiry, lifecycle and identity checks for verified sessions.
fn validate_current(
    session: &AuthenticatedSession,
    snapshot: &AccessSnapshot,
    clock: &dyn Clock,
) -> Result<(), AccessError> {
    let context = session.context();
    if snapshot.revision < session.auth_revision() {
        return Err(AccessError::StaleRevision);
    }
    let credential = &snapshot.credential;
    let membership = &snapshot.membership;
    if !snapshot.origin.matches(credential, snapshot.revision) {
        return Err(AccessError::IdentityMismatch);
    }
    let now = clock.unix_seconds();
    if credential.revoked_at().is_some() {
        return Err(AccessError::CredentialRevoked);
    }
    if session.expires_at().is_some_and(|expiry| now >= expiry)
        || credential.expires_at().is_some_and(|expiry| now >= expiry)
    {
        return Err(AccessError::CredentialExpired);
    }
    if !credential.is_valid_at(now) {
        return Err(AccessError::InvalidCredential);
    }
    if credential.id() != context.credential_id()
        || credential.principal_id() != context.principal_id()
        || credential.organization_id() != context.organization_id()
        || credential.audience_id() != context.audience_id()
        || membership.id() != context.membership_id()
        || membership.principal_id() != context.principal_id()
        || membership.organization_id() != context.organization_id()
    {
        return Err(AccessError::IdentityMismatch);
    }
    if !membership.is_active() {
        return Err(AccessError::InactiveMembership);
    }
    Ok(())
}

/// Reconstruct current identity only after a trusted adapter verifies an opaque
/// browser or host session. Raw credential IDs cannot invoke this boundary.
pub struct ResumeSession<'a> {
    /// Existing policy owner decides whether this original issuance may enter a session.
    pub policy: &'a dyn PolicyEvaluator,
    /// Verifies opaque session evidence and returns its credential binding.
    pub verifier: &'a dyn SessionVerifier,
    /// Reads current credential and membership state.
    pub access: &'a dyn AccessReader,
    /// Absolute expiry clock.
    pub clock: &'a dyn Clock,
}
impl ResumeSession<'_> {
    /// Verify `evidence`, then reconstruct identity from current registry state.
    pub async fn execute(
        &self,
        evidence: &SessionEvidence,
        audience: &AudienceId,
    ) -> Result<(AuthenticatedSession, AccessSnapshot), AccessError> {
        let verified = self.verifier.verify_session(evidence, audience).await?;
        let credential_id = verified.credential_id;
        let snapshot = self.access.read(&credential_id).await?;
        let credential = &snapshot.credential;
        let membership = &snapshot.membership;
        let now = self.clock.unix_seconds();
        if credential.revoked_at().is_some() {
            return Err(AccessError::CredentialRevoked);
        }
        if credential.expires_at().is_some_and(|expiry| now >= expiry) {
            return Err(AccessError::CredentialExpired);
        }
        if !credential.is_valid_at(now) {
            return Err(AccessError::InvalidCredential);
        }
        if credential.id() != &credential_id
            || credential.audience_id() != audience
            || credential.principal_id() != membership.principal_id()
            || credential.organization_id() != membership.organization_id()
        {
            return Err(AccessError::IdentityMismatch);
        }
        if !membership.is_active() {
            return Err(AccessError::InactiveMembership);
        }
        admit_session(self.policy, &snapshot)?;
        let session = AuthenticatedSession {
            context: AuthContext::new(
                credential.principal_id().clone(),
                credential.organization_id().clone(),
                membership.id().clone(),
                credential.id().clone(),
                credential.audience_id().clone(),
            ),
            expires_at: credential.expires_at().into(),
            auth_revision: snapshot.revision,
            kind: SessionKind::Person,
        };
        Ok((session, snapshot))
    }
}

/// Application use case assembled from trusted adapters by the composition root.
/// Borrows dependencies; owns no connections, global state, or background tasks.
pub struct AuthenticateSession<'a> {
    /// Existing policy owner decides whether this original issuance may enter a session.
    pub policy: &'a dyn PolicyEvaluator,
    /// Trusted proof verifier and credential-binding resolver.
    pub verifier: &'a dyn CredentialVerifier,
    /// Reader of coherent current credential/membership state.
    pub access: &'a dyn AccessReader,
    /// Absolute-time source sampled to check credential and proof expiry.
    pub clock: &'a dyn Clock,
}
impl AuthenticateSession<'_> {
    /// Authenticate opaque `evidence` for the configured deployment `audience`.
    ///
    /// Verifies proof, reads one access snapshot, checks binding/membership linkage,
    /// and samples the clock after those reads. The result expires at the earlier
    /// of proof and credential expiry. Verifier/store failures propagate; invalid
    /// lifetime, mismatched identity, and disabled membership return typed errors.
    ///
    /// Callers must enforce the returned deadline and reauthorize operations with
    /// current state. A revocation after the snapshot read is handled by gateway
    /// invalidation/admission rules, not by this one-time authentication call.
    pub async fn execute(
        &self,
        evidence: &CredentialEvidence,
        audience: &AudienceId,
    ) -> Result<AuthenticatedSession, AccessError> {
        self.execute_identified(evidence, audience)
            .await
            .map_err(|refused| refused.error)
    }

    /// [`Self::execute`], with a refusal naming the credential the proof
    /// verified, and its principal once the access snapshot was read.
    pub async fn execute_identified(
        &self,
        evidence: &CredentialEvidence,
        audience: &AudienceId,
    ) -> Result<AuthenticatedSession, RefusedSignIn> {
        let proof = self
            .verifier
            .verify(evidence, audience)
            .await
            .map_err(RefusedSignIn::anonymous)?;
        let id = proof.credential_id;
        let snapshot = self.access.read(&id).await.map_err(|error| RefusedSignIn {
            error,
            credential: Some(id.clone()),
            principal: None,
        })?;
        let refused = |error| RefusedSignIn {
            error,
            credential: Some(id.clone()),
            principal: Some(snapshot.credential.principal_id().clone()),
        };
        self.entered(proof.expires_at, &id, &snapshot, audience)
            .map_err(refused)
    }

    fn entered(
        &self,
        proof_expires_at: Option<u64>,
        id: &CredentialId,
        snapshot: &AccessSnapshot,
        audience: &AudienceId,
    ) -> Result<AuthenticatedSession, AccessError> {
        let credential = &snapshot.credential;
        let membership = &snapshot.membership;
        if credential.id() != id || credential.audience_id() != audience {
            return Err(AccessError::IdentityMismatch);
        }
        let now = self.clock.unix_seconds();
        if proof_expires_at.is_some_and(|expiry| expiry <= now) || !credential.is_valid_at(now) {
            return Err(AccessError::InvalidCredential);
        }
        if credential.principal_id() != membership.principal_id()
            || credential.organization_id() != membership.organization_id()
        {
            return Err(AccessError::IdentityMismatch);
        }
        if !membership.is_active() {
            return Err(AccessError::InactiveMembership);
        }
        admit_session(self.policy, snapshot)?;
        Ok(AuthenticatedSession {
            context: AuthContext::new(
                credential.principal_id().clone(),
                credential.organization_id().clone(),
                membership.id().clone(),
                credential.id().clone(),
                credential.audience_id().clone(),
            ),
            expires_at: proof_expires_at
                .into_iter()
                .chain(credential.expires_at())
                .min()
                .into(),
            auth_revision: snapshot.revision,
            kind: SessionKind::Person,
        })
    }
}

/// Renew an open session with a newer identity token (`connection.refresh`),
/// without reconnecting. The token must verify to the same credential the
/// session was opened with; the session's deadline, shared by every copy of
/// it, becomes that token's expiry: never later than a token the provider
/// issued (`TokenPathBound` in `docs/state/tla/services/auth/HostedSignIn.tla`).
/// A session with no deadline (an operator's) has nothing to refresh.
pub struct RefreshSession<'a> {
    pub policy: &'a dyn PolicyEvaluator,
    pub verifier: &'a dyn CredentialVerifier,
    pub access: &'a dyn AccessReader,
    pub clock: &'a dyn Clock,
}

impl RefreshSession<'_> {
    pub async fn execute(
        &self,
        session: &AuthenticatedSession,
        evidence: &CredentialEvidence,
    ) -> Result<u64, AccessError> {
        let context = session.context();
        if session.expires_at().is_none() {
            return Err(AccessError::InvalidCredential);
        }
        let proof = self
            .verifier
            .verify(evidence, context.audience_id())
            .await?;
        if &proof.credential_id != context.credential_id() {
            return Err(AccessError::IdentityMismatch);
        }
        let token_expiry = proof.expires_at.ok_or(AccessError::InvalidCredential)?;
        let snapshot = self.access.read(context.credential_id()).await?;
        let deadline = snapshot
            .credential
            .expires_at()
            .map_or(token_expiry, |own| own.min(token_expiry));
        let renewed = AuthenticatedSession {
            context: context.clone(),
            expires_at: Some(deadline).into(),
            auth_revision: session.auth_revision(),
            kind: session.kind(),
        };
        validate_current(&renewed, &snapshot, self.clock)?;
        admit_session(self.policy, &snapshot)?;
        session
            .expires_at
            .extend(deadline)
            .ok_or(AccessError::InvalidCredential)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefusedSignIn {
    pub error: AccessError,
    pub credential: Option<CredentialId>,
    pub principal: Option<PrincipalId>,
}

impl RefusedSignIn {
    fn anonymous(error: AccessError) -> Self {
        Self {
            error,
            credential: None,
            principal: None,
        }
    }
}

pub fn admit_session(
    policy: &dyn PolicyEvaluator,
    snapshot: &AccessSnapshot,
) -> Result<(), AccessError> {
    let credential = &snapshot.credential;
    if !snapshot.origin.matches(credential, snapshot.revision) {
        return Err(AccessError::IdentityMismatch);
    }
    let context = AuthContext::new(
        credential.principal_id().clone(),
        credential.organization_id().clone(),
        snapshot.membership.id().clone(),
        credential.id().clone(),
        credential.audience_id().clone(),
    );
    let action = Action::new("session.enter").map_err(|_| AccessError::Unavailable)?;
    // The credential itself is the subject of entry, not a conversation grant.
    let resource = Resource::new(
        credential.organization_id().clone(),
        ResourceId::new(credential.id().as_str()).map_err(|_| AccessError::Unavailable)?,
    );
    match policy.evaluate(&context, &action, &resource, snapshot)? {
        Decision::Allow => Ok(()),
        Decision::Deny => Err(AccessError::Denied),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        application::ports::{
            AccessSnapshot, PortFuture, VerifiedCredential, VerifiedSessionCredential,
        },
        domain::*,
    };
    use std::{
        future::Future,
        task::{Context, Poll, Waker},
    };

    struct EntryPolicy(Result<Decision, AccessError>);
    impl PolicyEvaluator for EntryPolicy {
        fn evaluate(
            &self,
            _: &AuthContext,
            _: &Action,
            _: &Resource,
            _: &AccessSnapshot,
        ) -> Result<Decision, AccessError> {
            self.0
        }
    }

    struct Adapter {
        snapshot: AccessSnapshot,
        now: u64,
    }
    impl CredentialVerifier for Adapter {
        fn verify<'a>(
            &'a self,
            evidence: &'a CredentialEvidence,
            _: &'a AudienceId,
        ) -> PortFuture<'a, VerifiedCredential> {
            Box::pin(async move {
                if evidence.expose_bytes() != b"test" {
                    return Err(AccessError::InvalidCredential);
                }
                Ok(VerifiedCredential {
                    credential_id: CredentialId::new("credential").unwrap(),
                    expires_at: Some(18),
                })
            })
        }
    }
    impl SessionVerifier for Adapter {
        fn verify_session<'a>(
            &'a self,
            evidence: &'a SessionEvidence,
            _: &'a AudienceId,
        ) -> PortFuture<'a, VerifiedSessionCredential> {
            Box::pin(async move {
                if evidence.expose_bytes() != b"browser-session" {
                    return Err(AccessError::InvalidCredential);
                }
                Ok(VerifiedSessionCredential {
                    credential_id: CredentialId::new("credential").unwrap(),
                })
            })
        }
    }
    impl AccessReader for Adapter {
        fn read<'a>(&'a self, _: &'a CredentialId) -> PortFuture<'a, AccessSnapshot> {
            Box::pin(async { Ok(self.snapshot.clone()) })
        }
    }
    impl Clock for Adapter {
        fn unix_milliseconds(&self) -> u64 {
            self.now * 1000
        }
    }
    fn fixture(org: &str, status: MembershipStatus) -> Adapter {
        Adapter {
            snapshot: {
                let credential = Credential::new(
                    CredentialId::new("credential").unwrap(),
                    PrincipalId::new("person").unwrap(),
                    OrganizationId::new("org").unwrap(),
                    AudienceId::new("local").unwrap(),
                    10,
                    20,
                    vec![],
                )
                .unwrap();
                let membership = Membership::new(
                    MembershipId::new("member").unwrap(),
                    PrincipalId::new("person").unwrap(),
                    OrganizationId::new(org).unwrap(),
                    MembershipRole::Member,
                    status,
                );
                let revision = 1;
                // This fixture explicitly creates its own original product issuance.
                let original = crate::domain::CredentialTransition::new(
                    credential.id().clone(),
                    None,
                    crate::domain::CredentialLifecycle {
                        issued_at: credential.issued_at(),
                        expires_at: credential.expires_at(),
                        revoked_at: None,
                    },
                    crate::domain::TransitionCause::Issued(
                        crate::domain::IssuanceCause::AdminIssue,
                    ),
                    crate::domain::Initiator::LocalOperator,
                    credential.issued_at(),
                )
                .unwrap();
                let origin = crate::application::origin::CredentialOrigin::restore(
                    crate::application::dto::CredentialTransitionDto::record(&original, 1, 1, None),
                    &credential,
                )
                .unwrap();
                AccessSnapshot {
                    revocation: None,
                    credential,
                    membership,
                    principal_kind: crate::domain::PrincipalKind::Human,
                    standing: crate::application::ports::PersonStanding::Active,
                    view_revision: None,
                    revision,
                    origin,
                }
            },
            now: 10,
        }
    }
    // These contract doubles complete immediately. No async runtime dependency.
    fn ready<T>(future: impl Future<Output = T>) -> T {
        let waker = Waker::noop();
        match std::pin::pin!(future)
            .as_mut()
            .poll(&mut Context::from_waker(waker))
        {
            Poll::Ready(value) => value,
            Poll::Pending => panic!("test adapter unexpectedly yielded"),
        }
    }
    fn authenticate(
        adapter: &Adapter,
        audience: &str,
        token: &[u8],
    ) -> Result<AuthenticatedSession, AccessError> {
        ready(
            AuthenticateSession {
                policy: &EntryPolicy(Ok(Decision::Allow)),
                verifier: adapter,
                access: adapter,
                clock: adapter,
            }
            .execute(
                &CredentialEvidence::new(token.to_vec()).unwrap(),
                &AudienceId::new(audience).unwrap(),
            ),
        )
    }
    struct Renewal(&'static str, Option<u64>);
    impl CredentialVerifier for Renewal {
        fn verify<'a>(
            &'a self,
            _: &'a CredentialEvidence,
            _: &'a AudienceId,
        ) -> PortFuture<'a, VerifiedCredential> {
            Box::pin(async move {
                Ok(VerifiedCredential {
                    credential_id: CredentialId::new(self.0).unwrap(),
                    expires_at: self.1,
                })
            })
        }
    }
    fn refresh(
        adapter: &Adapter,
        session: &AuthenticatedSession,
        renewal: Renewal,
    ) -> Result<u64, AccessError> {
        ready(
            RefreshSession {
                policy: &EntryPolicy(Ok(Decision::Allow)),
                verifier: &renewal,
                access: adapter,
                clock: adapter,
            }
            .execute(session, &CredentialEvidence::new(b"next".to_vec()).unwrap()),
        )
    }
    #[test]
    fn a_refresh_moves_the_deadline_of_every_copy_to_the_new_tokens_expiry() {
        let mut adapter = fixture("org", MembershipStatus::Active);
        let session = authenticate(&adapter, "local", b"test").unwrap();
        let held_by_a_read = session.clone();
        assert_eq!(session.expires_at(), Some(18));
        adapter.now = 15;
        assert_eq!(
            refresh(&adapter, &session, Renewal("credential", Some(19))),
            Ok(19)
        );
        assert_eq!(held_by_a_read.expires_at(), Some(19));
        assert_eq!(
            refresh(&adapter, &session, Renewal("someone-else", Some(19))),
            Err(AccessError::IdentityMismatch)
        );
        assert_eq!(
            refresh(&adapter, &session, Renewal("credential", None)),
            Err(AccessError::InvalidCredential)
        );
        assert_eq!(
            refresh(&adapter, &session, Renewal("credential", Some(25))),
            Ok(20)
        );
        assert_eq!(session.expires_at(), Some(20));
        assert_eq!(
            refresh(&adapter, &session, Renewal("credential", Some(19))),
            Ok(20)
        );
        assert_eq!(held_by_a_read.expires_at(), Some(20));
    }
    #[test]
    fn opaque_session_resolves_current_identity_revision_and_audience() {
        let adapter = fixture("org", MembershipStatus::Active);
        let audience = AudienceId::new("local").unwrap();
        let id = CredentialId::new("credential").unwrap();
        let reader = ResumeSession {
            policy: &EntryPolicy(Ok(Decision::Allow)),
            verifier: &adapter,
            access: &adapter,
            clock: &adapter,
        };
        let evidence = SessionEvidence::new(b"browser-session".to_vec()).unwrap();
        let (session, snapshot) = ready(reader.execute(&evidence, &audience)).unwrap();
        assert_eq!(session.context().credential_id(), &id);
        assert_eq!(session.context().membership_id().as_str(), "member");
        assert_eq!(session.auth_revision(), snapshot.revision);
        assert_eq!(session.expires_at(), Some(20));
        assert!(matches!(
            ready(reader.execute(&evidence, &AudienceId::new("other").unwrap())),
            Err(AccessError::IdentityMismatch)
        ));
        let forged = SessionEvidence::new(b"credential".to_vec()).unwrap();
        assert!(matches!(
            ready(reader.execute(&forged, &audience)),
            Err(AccessError::InvalidCredential)
        ));
        let mut expired = adapter;
        expired.now = 20;
        assert!(matches!(
            ready(
                ResumeSession {
                    policy: &EntryPolicy(Ok(Decision::Allow)),
                    verifier: &expired,
                    access: &expired,
                    clock: &expired,
                }
                .execute(&evidence, &audience)
            ),
            Err(AccessError::CredentialExpired)
        ));
    }

    #[test]
    fn opaque_session_resolution_rejects_current_revocation_membership_and_linkage() {
        let audience = AudienceId::new("local").unwrap();
        let evidence = SessionEvidence::new(b"browser-session".to_vec()).unwrap();
        let mut revoked = fixture("org", MembershipStatus::Active);
        revoked.snapshot.credential.restore_revoked_at(10).unwrap();
        assert!(matches!(
            ready(
                ResumeSession {
                    policy: &EntryPolicy(Ok(Decision::Allow)),
                    verifier: &revoked,
                    access: &revoked,
                    clock: &revoked,
                }
                .execute(&evidence, &audience)
            ),
            Err(AccessError::CredentialRevoked)
        ));

        let inactive = fixture("org", MembershipStatus::Disabled);
        assert!(matches!(
            ready(
                ResumeSession {
                    policy: &EntryPolicy(Ok(Decision::Allow)),
                    verifier: &inactive,
                    access: &inactive,
                    clock: &inactive,
                }
                .execute(&evidence, &audience)
            ),
            Err(AccessError::InactiveMembership)
        ));

        let mut current = fixture("org", MembershipStatus::Active);
        current.snapshot.credential = Credential::new(
            CredentialId::new("other-credential").unwrap(),
            PrincipalId::new("person").unwrap(),
            OrganizationId::new("org").unwrap(),
            AudienceId::new("local").unwrap(),
            10,
            20,
            vec![],
        )
        .unwrap();
        assert!(matches!(
            ready(
                ResumeSession {
                    policy: &EntryPolicy(Ok(Decision::Allow)),
                    verifier: &current,
                    access: &current,
                    clock: &current,
                }
                .execute(&evidence, &audience)
            ),
            Err(AccessError::IdentityMismatch)
        ));
    }

    #[test]
    fn independent_injected_adapters_do_not_share_identity_state() {
        let good = fixture("org", MembershipStatus::Active);
        let other = fixture("other", MembershipStatus::Active);
        let authenticated = authenticate(&good, "local", b"test").unwrap();
        assert_eq!(authenticated.expires_at(), Some(18));
        assert_eq!(authenticated.auth_revision, 1);
        assert_eq!(
            authenticate(&good, "local", b"test")
                .unwrap()
                .context
                .organization_id()
                .as_str(),
            "org"
        );
        assert_eq!(
            authenticate(&other, "local", b"test"),
            Err(AccessError::IdentityMismatch)
        );
        assert!(authenticate(&good, "local", b"test").is_ok());
    }
    #[test]
    fn rejects_invalid_secret_audience_membership_and_time() {
        let mut adapter = fixture("org", MembershipStatus::Active);
        assert_eq!(
            authenticate(&adapter, "local", b"wrong"),
            Err(AccessError::InvalidCredential)
        );
        assert_eq!(
            authenticate(&adapter, "other", b"test"),
            Err(AccessError::IdentityMismatch)
        );
        for now in [9, 18, 20, 21] {
            adapter.now = now;
            assert_eq!(
                authenticate(&adapter, "local", b"test"),
                Err(AccessError::InvalidCredential)
            );
        }
        let disabled = fixture("org", MembershipStatus::Disabled);
        assert_eq!(
            authenticate(&disabled, "local", b"test"),
            Err(AccessError::InactiveMembership)
        );
        adapter.now = 15;
        adapter.snapshot.credential.restore_revoked_at(15).unwrap();
        assert_eq!(
            authenticate(&adapter, "local", b"test"),
            Err(AccessError::InvalidCredential)
        );
    }
    #[test]
    fn both_entry_paths_propagate_policy_refusal_and_unavailability() {
        let adapter = fixture("org", MembershipStatus::Active);
        let audience = AudienceId::new("local").unwrap();
        let proof = CredentialEvidence::new(b"test".to_vec()).unwrap();
        let session = SessionEvidence::new(b"browser-session".to_vec()).unwrap();
        for (answer, expected) in [
            (Ok(Decision::Deny), AccessError::Denied),
            (Err(AccessError::Unavailable), AccessError::Unavailable),
        ] {
            let policy = EntryPolicy(answer);
            assert_eq!(
                ready(
                    AuthenticateSession {
                        verifier: &adapter,
                        access: &adapter,
                        clock: &adapter,
                        policy: &policy
                    }
                    .execute(&proof, &audience)
                )
                .unwrap_err(),
                expected
            );
            assert_eq!(
                ready(
                    ResumeSession {
                        verifier: &adapter,
                        access: &adapter,
                        clock: &adapter,
                        policy: &policy
                    }
                    .execute(&session, &audience)
                )
                .unwrap_err(),
                expected
            );
        }
    }
}
