//! Plain OpenID Connect identity-token verification for a hosted gateway.
//! Provider specifics (which claim names the organization and the role) are
//! settings, so the WorkOS adapter and the stress suite's fake provider use
//! the same verifier.
pub mod jwt;
#[cfg(test)]
mod tests;

use crate::adapters::provider_json;
use crate::application::identity_verifier::{
    ExternalIdentity, ExternalRole, IdentityVerifier, PresentedToken, SignInDescriptor,
};
use crate::application::ports::{AccessError, CredentialEvidence, PortFuture};
use jwt::Jwk;
use serde_json::{Map, Value};
use std::sync::Arc;
use tokio::sync::Mutex;

/// Allowed clock difference with the provider for `iat` and `nbf`. Expiry
/// gets none: a token is refused at its `exp`.
const SKEW_SECONDS: u64 = 60;
/// An unknown `kid` reads the keys again at most this often, so a stream of
/// forged kids cannot make the gateway hammer the provider.
const KEY_REFRESH_SECONDS: u64 = 30;
/// A key set read longer ago than this is read again before any key in it is
/// trusted, so a key the provider withdrew stops working within this time.
const KEY_MAX_AGE_SECONDS: u64 = 300;

/// Fetches a JSON document over HTTPS (loopback HTTP is allowed for tests).
/// Composition supplies it; this crate opens no socket.
pub trait JsonFetch: Send + Sync {
    fn get<'a>(&'a self, url: &'a str) -> PortFuture<'a, Vec<u8>>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OidcSettings {
    /// Exact issuer URL; must equal the discovery document's `issuer` and
    /// every token's `iss`.
    pub issuer: String,
    /// The OAuth client id clients sign in with. An ID token names it in
    /// `aud`; an access token names it in `client_id`.
    pub client_id: String,
    /// The `aud` every presented token must name: the client id for an ID
    /// token, the resource or environment an access token was issued for.
    pub token_audience: String,
    /// The organization deployment's id, published to clients.
    pub audience: String,
    /// The claim that names the provider's organization (WorkOS: `org_id`).
    pub organization_claim: String,
    /// The provider's id of this deployment's organization.
    pub organization: String,
    /// The claim that names the member's role, if the provider sends one.
    pub role_claim: Option<String>,
    /// The role value that means admin. Anything else is member.
    pub admin_role: String,
    /// Scopes clients ask for; `openid` is always added.
    pub scopes: Vec<String>,
    /// Extra authorize parameters the provider needs (the organization to
    /// sign in to, for example).
    pub authorize_parameters: Vec<(String, String)>,
    /// The token clients present: the one carrying `organization_claim`.
    pub presented_token: PresentedToken,
}

struct KeyCache {
    keys: Vec<Jwk>,
    fetched_at: Option<u64>,
}

pub struct OidcVerifier {
    settings: OidcSettings,
    fetch: Arc<dyn JsonFetch>,
    keys: Mutex<KeyCache>,
}

impl OidcVerifier {
    pub fn new(settings: OidcSettings, fetch: Arc<dyn JsonFetch>) -> Self {
        Self {
            settings,
            fetch,
            keys: Mutex::new(KeyCache {
                keys: Vec::new(),
                fetched_at: None,
            }),
        }
    }

    pub fn settings(&self) -> &OidcSettings {
        &self.settings
    }

    /// Read the issuer's discovery document and its JWKS. The document's
    /// `issuer` must be exactly the configured one (OpenID Connect
    /// Discovery 1.0, section 4.3).
    async fn fetch_keys(&self) -> Result<Vec<Jwk>, AccessError> {
        let discovery_url = format!(
            "{}/.well-known/openid-configuration",
            self.settings.issuer.trim_end_matches('/')
        );
        let discovery = provider_json::decode(&self.fetch.get(&discovery_url).await?)
            .ok_or(AccessError::Unavailable)?;
        if discovery.get("issuer").and_then(Value::as_str) != Some(self.settings.issuer.as_str()) {
            return Err(AccessError::Unavailable);
        }
        let jwks_uri = discovery
            .get("jwks_uri")
            .and_then(Value::as_str)
            .ok_or(AccessError::Unavailable)?;
        jwt::parse_jwks(&self.fetch.get(jwks_uri).await?).ok_or(AccessError::Unavailable)
    }

    /// The key for `kid`. The keys are read again when the last read is
    /// older than [`KEY_MAX_AGE_SECONDS`], whatever `kid` names, or when
    /// `kid` is unknown and the last read is older than
    /// [`KEY_REFRESH_SECONDS`]. A read that fails leaves no key trusted past
    /// its age.
    async fn key(&self, kid: Option<&str>, now: u64) -> Result<Option<Jwk>, AccessError> {
        let mut cache = self.keys.lock().await;
        let find = |keys: &[Jwk]| -> Option<Jwk> {
            match kid {
                Some(kid) => keys
                    .iter()
                    .find(|key| key.kid.as_deref() == Some(kid))
                    .cloned(),
                None if keys.len() == 1 => keys.first().cloned(),
                None => None,
            }
        };
        let younger_than = |seconds: u64| {
            cache
                .fetched_at
                .is_some_and(|at| now < at.saturating_add(seconds))
        };
        if younger_than(KEY_MAX_AGE_SECONDS) {
            if let Some(found) = find(&cache.keys) {
                return Ok(Some(found));
            }
            if younger_than(KEY_REFRESH_SECONDS) {
                return Ok(None);
            }
        }
        let keys = self.fetch_keys().await?;
        cache.keys = keys;
        cache.fetched_at = Some(now);
        Ok(find(&cache.keys))
    }

    /// Every claim check after the signature: issuer, audience, authorized
    /// party, lifetime, subject, organization and role.
    fn identity(
        &self,
        claims: &Map<String, Value>,
        now: u64,
    ) -> Result<ExternalIdentity, AccessError> {
        let invalid = AccessError::InvalidCredential;
        let text = |name: &str| claims.get(name).and_then(Value::as_str);
        let number = |name: &str| claims.get(name).and_then(Value::as_u64);
        if text("iss") != Some(self.settings.issuer.as_str()) {
            return Err(invalid);
        }
        let client = self.settings.client_id.as_str();
        let audiences: Vec<&str> = match claims.get("aud") {
            Some(Value::String(one)) => vec![one.as_str()],
            Some(Value::Array(many)) => many.iter().filter_map(Value::as_str).collect(),
            _ => return Err(invalid),
        };
        if !audiences.contains(&self.settings.token_audience.as_str()) {
            return Err(invalid);
        }
        match self.settings.presented_token {
            PresentedToken::IdToken => {
                if audiences.len() > 1 && text("azp") != Some(client) {
                    return Err(invalid);
                }
                if text("azp").is_some_and(|azp| azp != client) {
                    return Err(invalid);
                }
            }
            PresentedToken::AccessToken => {
                if text("client_id") != Some(client) {
                    return Err(invalid);
                }
            }
        }
        let expires_at = number("exp").ok_or(invalid)?;
        if now >= expires_at {
            return Err(AccessError::InvalidCredential);
        }
        if number("nbf").is_some_and(|nbf| nbf > now.saturating_add(SKEW_SECONDS)) {
            return Err(invalid);
        }
        let issued_at = number("iat").ok_or(invalid)?;
        if issued_at > now.saturating_add(SKEW_SECONDS) {
            return Err(invalid);
        }
        let subject = text("sub")
            .filter(|sub| !sub.is_empty() && sub.len() <= 256)
            .ok_or(invalid)?;
        let organization = text(&self.settings.organization_claim).ok_or(invalid)?;
        if organization != self.settings.organization {
            return Err(invalid);
        }
        let role = match &self.settings.role_claim {
            Some(claim) if text(claim) == Some(self.settings.admin_role.as_str()) => {
                ExternalRole::Admin
            }
            _ => ExternalRole::Member,
        };
        Ok(ExternalIdentity {
            issuer: self.settings.issuer.clone(),
            subject: subject.to_owned(),
            organization: organization.to_owned(),
            role,
            issued_at,
            expires_at,
        })
    }
}

impl IdentityVerifier for OidcVerifier {
    fn verify<'a>(
        &'a self,
        token: &'a CredentialEvidence,
        now: u64,
    ) -> PortFuture<'a, ExternalIdentity> {
        Box::pin(async move {
            let unverified =
                jwt::split(token.expose_bytes()).ok_or(AccessError::InvalidCredential)?;
            if !matches!(unverified.alg.as_str(), "RS256" | "ES256") {
                return Err(AccessError::InvalidCredential);
            }
            let key = self
                .key(unverified.kid.as_deref(), now)
                .await?
                .ok_or(AccessError::InvalidCredential)?;
            let claims = unverified
                .verify(&key.key)
                .ok_or(AccessError::InvalidCredential)?;
            self.identity(&claims, now)
        })
    }

    fn descriptor(&self) -> SignInDescriptor {
        let mut scopes = vec!["openid".to_owned()];
        for scope in &self.settings.scopes {
            if !scopes.contains(scope) {
                scopes.push(scope.clone());
            }
        }
        SignInDescriptor {
            issuer: self.settings.issuer.clone(),
            client_id: self.settings.client_id.clone(),
            audience: self.settings.audience.clone(),
            scopes,
            authorize_parameters: self.settings.authorize_parameters.clone(),
            presented_token: self.settings.presented_token,
        }
    }
}
