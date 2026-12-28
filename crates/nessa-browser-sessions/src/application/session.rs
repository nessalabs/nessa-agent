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
        let replaced = self
            .store
            .insert(id, session, prior.map(str::to_owned), now)
            .await?;
        Ok((idle_expires_at - now, replaced))
    }
}
