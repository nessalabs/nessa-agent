use crate::domain::value_objects::{BrowserSessionOrigin, BrowserSessionState, RemovalReason};
use nessa_auth_ports::application::ports::{
    AccessError, AccessRefusal, CredentialEvidence, PortFuture, SessionEvidence, SessionVerifier,
    VerifiedSessionCredential,
};
use nessa_auth_ports::domain::CredentialId;

pub trait TrustedOrigins: Send + Sync {
    fn admits_session_origin(&self, origin: &BrowserSessionOrigin) -> bool;
}

pub trait SessionStore: Send + Sync {
    fn insert<'a>(
        &'a self,
        id: String,
        session: BrowserSessionState,
        prior: Option<String>,
        now: u64,
    ) -> PortFuture<'a, Option<(String, BrowserSessionState)>>;
    fn get<'a>(&'a self, id: String) -> PortFuture<'a, Option<BrowserSessionState>>;
    fn remove<'a>(
        &'a self,
        id: String,
        now: u64,
        reason: RemovalReason,
        initiator: Option<CredentialId>,
    ) -> PortFuture<'a, ()>;
    fn abandon_login<'a>(
        &'a self,
        id: String,
        prior: Option<(String, BrowserSessionState)>,
        now: u64,
    ) -> PortFuture<'a, ()>;
    fn renew<'a>(
        &'a self,
        id: String,
        now: u64,
        initiator: CredentialId,
    ) -> PortFuture<'a, BrowserSessionState>;
}

pub fn invalidation_reason(error: AccessError) -> Option<RemovalReason> {
    match error.refusal()? {
        AccessRefusal::CredentialRevoked => Some(RemovalReason::CredentialRevoked),
        AccessRefusal::CredentialExpired => Some(RemovalReason::CredentialExpired),
        AccessRefusal::InactiveMembership => Some(RemovalReason::InactiveMembership),
        AccessRefusal::IdentityMismatch => Some(RemovalReason::IdentityMismatch),
        AccessRefusal::InvalidCredential => Some(RemovalReason::InvalidCredential),
        AccessRefusal::Denied => None,
    }
}

pub struct ReadBrowserSession<'a> {
    pub store: &'a dyn SessionStore,
}
impl ReadBrowserSession<'_> {
    pub async fn execute(
        &self,
        id: &str,
        now: u64,
    ) -> Result<Option<BrowserSessionState>, AccessError> {
        let Some(session) = self.store.get(id.to_owned()).await? else {
            return Ok(None);
        };
        let Some(reason) = session.expiration_reason(now) else {
            return Ok(Some(session));
        };
        self.store.remove(id.to_owned(), now, reason, None).await?;
        Ok(None)
    }
}

#[derive(Clone, Copy)]
pub struct BrowserSessionVerifier<'a> {
    pub store: &'a dyn SessionStore,
    pub expected_origin: &'a str,
    pub served: &'a dyn TrustedOrigins,
    pub now: u64,
}
impl SessionVerifier for BrowserSessionVerifier<'_> {
    fn verify_session<'a>(
        &'a self,
        evidence: &'a SessionEvidence,
        _: &'a nessa_auth_ports::domain::AudienceId,
    ) -> PortFuture<'a, VerifiedSessionCredential> {
        Box::pin(async move {
            let expected_origin = BrowserSessionOrigin::new(self.expected_origin.to_owned())
                .filter(|origin| self.served.admits_session_origin(origin))
                .ok_or(AccessError::InvalidCredential)?;
            let id = std::str::from_utf8(evidence.expose_bytes())
                .ok()
                .filter(|id| id.len() == 64 && id.as_bytes().iter().all(u8::is_ascii_hexdigit))
                .ok_or(AccessError::InvalidCredential)?;
            let session = ReadBrowserSession { store: self.store }
                .execute(id, self.now)
                .await?
                .filter(|session| session.origin() == expected_origin.as_str())
                .ok_or(AccessError::InvalidCredential)?;
            Ok(VerifiedSessionCredential {
                credential_id: session.credential_id().clone(),
            })
        })
    }
}

pub struct SignIn<'a> {
    pub authentication: nessa_auth_ports::application::session::AuthenticateSession<'a>,
    pub store: &'a dyn SessionStore,
    pub audience: &'a nessa_auth_ports::domain::AudienceId,
    pub served: &'a dyn TrustedOrigins,
}
impl SignIn<'_> {
    pub async fn execute(
        &self,
        token: String,
        origin: String,
        id: String,
        prior: Option<&str>,
    ) -> Result<(u64, Option<(String, BrowserSessionState)>), AccessError> {
        let origin = BrowserSessionOrigin::new(origin)
            .filter(|origin| self.served.admits_session_origin(origin))
            .ok_or(AccessError::InvalidCredential)?;
        let evidence = CredentialEvidence::new(token.into_bytes())?;
        let identity = self
            .authentication
            .execute(&evidence, self.audience)
            .await?;
        let now = self.authentication.clock.unix_seconds();
        let session =
            BrowserSessionState::new(identity.context().credential_id().clone(), origin, now)
                .ok_or(AccessError::InvalidCredential)?
                .ending_at(identity.expires_at());
        let idle_expires_at = session.cookie_expires_at();
        if idle_expires_at <= now {
            return Err(AccessError::CredentialExpired);
        }
        let replaced = self
            .store
            .insert(id, session, prior.map(str::to_owned), now)
            .await?;
        Ok((idle_expires_at.saturating_sub(now), replaced))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_auth_ports::application::dto::CredentialTransitionDto;
    use nessa_auth_ports::application::origin::CredentialOrigin;
    use nessa_auth_ports::application::ports::{
        AccessReader, AccessSnapshot, Clock, CredentialVerifier, Decision, PersonStanding,
        PolicyEvaluator, VerifiedCredential,
    };
    use nessa_auth_ports::application::session::AuthenticateSession;
    use nessa_auth_ports::domain::{
        Action, AudienceId, AuthContext, Credential, CredentialId, Initiator, IssuanceCause,
        Membership, MembershipId, MembershipRole, MembershipStatus, OrganizationId, PrincipalId,
        PrincipalKind, Resource,
    };
    use std::future::Future;
    use std::pin::pin;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::task::{Context, Poll, Waker};

    fn block_on_ready<F: Future>(future: F) -> F::Output {
        let mut future = pin!(future);
        let waker = Waker::noop();
        let mut cx = Context::from_waker(waker);
        match future.as_mut().poll(&mut cx) {
            Poll::Ready(output) => output,
            Poll::Pending => panic!("expected immediately ready future"),
        }
    }

    struct SteppingClock {
        times: Vec<u64>,
        index: AtomicUsize,
    }
    impl Clock for SteppingClock {
        fn unix_milliseconds(&self) -> u64 {
            let idx = self.index.fetch_add(1, Ordering::SeqCst);
            self.times
                .get(idx)
                .copied()
                .unwrap_or_else(|| *self.times.last().unwrap_or(&0))
                * 1_000
        }
    }

    struct AllowPolicy;
    impl PolicyEvaluator for AllowPolicy {
        fn evaluate(
            &self,
            _: &AuthContext,
            _: &Action,
            _: &Resource,
            _: &AccessSnapshot,
        ) -> Result<Decision, AccessError> {
            Ok(Decision::Allow)
        }
    }

    struct FixedVerifier {
        credential_id: CredentialId,
        expires_at: Option<u64>,
    }
    impl CredentialVerifier for FixedVerifier {
        fn verify<'a>(
            &'a self,
            _: &'a CredentialEvidence,
            _: &'a AudienceId,
        ) -> PortFuture<'a, VerifiedCredential> {
            let credential_id = self.credential_id.clone();
            let expires_at = self.expires_at;
            Box::pin(async move {
                Ok(VerifiedCredential {
                    credential_id,
                    expires_at,
                })
            })
        }
    }

    struct FixedAccess {
        snapshot: AccessSnapshot,
    }
    impl AccessReader for FixedAccess {
        fn read<'a>(&'a self, _: &'a CredentialId) -> PortFuture<'a, AccessSnapshot> {
            let snapshot = self.snapshot.clone();
            Box::pin(async move { Ok(snapshot) })
        }
    }

    struct AllowAllOrigins;
    impl TrustedOrigins for AllowAllOrigins {
        fn admits_session_origin(&self, _: &BrowserSessionOrigin) -> bool {
            true
        }
    }

    struct RecordingStore {
        inserted: AtomicBool,
    }
    impl SessionStore for RecordingStore {
        fn insert<'a>(
            &'a self,
            _: String,
            _: BrowserSessionState,
            _: Option<String>,
            _: u64,
        ) -> PortFuture<'a, Option<(String, BrowserSessionState)>> {
            self.inserted.store(true, Ordering::SeqCst);
            Box::pin(async { Ok(None) })
        }
        fn get<'a>(&'a self, _: String) -> PortFuture<'a, Option<BrowserSessionState>> {
            Box::pin(async { Ok(None) })
        }
        fn remove<'a>(
            &'a self,
            _: String,
            _: u64,
            _: RemovalReason,
            _: Option<CredentialId>,
        ) -> PortFuture<'a, ()> {
            Box::pin(async { Ok(()) })
        }
        fn abandon_login<'a>(
            &'a self,
            _: String,
            _: Option<(String, BrowserSessionState)>,
            _: u64,
        ) -> PortFuture<'a, ()> {
            Box::pin(async { Ok(()) })
        }
        fn renew<'a>(
            &'a self,
            _: String,
            _: u64,
            _: CredentialId,
        ) -> PortFuture<'a, BrowserSessionState> {
            Box::pin(async { Err(AccessError::Unavailable) })
        }
    }

    fn test_snapshot(
        credential_id: &CredentialId,
        audience: &AudienceId,
        expires_at: Option<u64>,
    ) -> AccessSnapshot {
        let org = OrganizationId::new("org-1").unwrap();
        let principal = PrincipalId::new("user-1").unwrap();
        let credential = Credential::new(
            credential_id.clone(),
            principal.clone(),
            org.clone(),
            audience.clone(),
            1,
            expires_at,
            Vec::new(),
        )
        .unwrap();
        let transition = credential
            .issued(
                IssuanceCause::Bootstrap,
                Initiator::Principal(principal.clone()),
            )
            .unwrap();
        let origin = CredentialOrigin::restore(
            CredentialTransitionDto::record(&transition, 1, 1, None),
            &credential,
        )
        .unwrap();
        let membership = Membership::new(
            MembershipId::new("mem-1").unwrap(),
            principal,
            org,
            MembershipRole::Member,
            MembershipStatus::Active,
        );
        AccessSnapshot {
            origin,
            revocation: None,
            credential,
            membership,
            principal_kind: PrincipalKind::Human,
            standing: PersonStanding::Active,
            view_revision: None,
            revision: 1,
        }
    }

    #[test]
    fn sign_in_rejects_when_clock_advances_past_identity_expiry() {
        let credential_id = CredentialId::new("cred-1").unwrap();
        let audience = AudienceId::new("aud-1").unwrap();
        let policy = AllowPolicy;
        let verifier = FixedVerifier {
            credential_id: credential_id.clone(),
            expires_at: Some(101),
        };
        let access = FixedAccess {
            snapshot: test_snapshot(&credential_id, &audience, Some(101)),
        };
        let clock = SteppingClock {
            times: vec![100, 105],
            index: AtomicUsize::new(0),
        };
        let store = RecordingStore {
            inserted: AtomicBool::new(false),
        };
        let served = AllowAllOrigins;
        let sign_in = SignIn {
            authentication: AuthenticateSession {
                policy: &policy,
                verifier: &verifier,
                access: &access,
                clock: &clock,
            },
            store: &store,
            audience: &audience,
            served: &served,
        };

        let result = block_on_ready(sign_in.execute(
            "token".to_owned(),
            "https://app.example.com".to_owned(),
            "a".repeat(64),
            None,
        ));
        assert_eq!(result, Err(AccessError::CredentialExpired));
        assert!(!store.inserted.load(Ordering::SeqCst));
    }

    #[test]
    fn sign_in_rejects_when_clock_equals_identity_expiry() {
        let credential_id = CredentialId::new("cred-1").unwrap();
        let audience = AudienceId::new("aud-1").unwrap();
        let policy = AllowPolicy;
        let verifier = FixedVerifier {
            credential_id: credential_id.clone(),
            expires_at: Some(101),
        };
        let access = FixedAccess {
            snapshot: test_snapshot(&credential_id, &audience, Some(101)),
        };
        let clock = SteppingClock {
            times: vec![100, 101],
            index: AtomicUsize::new(0),
        };
        let store = RecordingStore {
            inserted: AtomicBool::new(false),
        };
        let served = AllowAllOrigins;
        let sign_in = SignIn {
            authentication: AuthenticateSession {
                policy: &policy,
                verifier: &verifier,
                access: &access,
                clock: &clock,
            },
            store: &store,
            audience: &audience,
            served: &served,
        };

        let result = block_on_ready(sign_in.execute(
            "token".to_owned(),
            "https://app.example.com".to_owned(),
            "a".repeat(64),
            None,
        ));
        assert_eq!(result, Err(AccessError::CredentialExpired));
        assert!(!store.inserted.load(Ordering::SeqCst));
    }
}
