//! Plain OpenID Connect identity-token verification for a hosted gateway.
//! Provider specifics (which claim names the organization and the role) are
//! settings, so the WorkOS adapter and the stress suite's fake provider use
//! the same verifier.
pub mod jwt;
#[cfg(any(test, feature = "contract-tests"))]
pub mod test_support;
#[cfg(test)]
mod tests;

use crate::adapters::provider_json;
use crate::application::identity_verifier::{
    ExternalIdentity, ExternalProfile, ExternalRole, IdentityVerifier, PresentedToken,
    SignInDescriptor,
};
use crate::application::ports::{AccessError, CredentialEvidence, PortFuture};
use crate::domain::NormalizedEmail;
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

const MAX_NAME_CLAIM_BYTES: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tenancy {
    Claim { name: String, value: String },
    WholeIssuer { organization: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmailTrust {
    Claim,
    None,
}

pub fn default_name_claims() -> Vec<String> {
    vec!["name".to_owned(), "preferred_username".to_owned()]
}

fn role_of(claim: Option<&Value>, admin_role: &str) -> ExternalRole {
    let admin = match claim {
        Some(Value::String(one)) => one == admin_role,
        Some(Value::Array(many)) => many.iter().any(|each| each.as_str() == Some(admin_role)),
        _ => false,
    };
    if admin {
        ExternalRole::Admin
    } else {
        ExternalRole::Member
    }
}

fn name_of(claims: &Map<String, Value>, name_claims: &[String]) -> Option<String> {
    name_claims
        .iter()
        .filter_map(|claim| claims.get(claim).and_then(Value::as_str))
        .map(str::trim)
        .find(|name| !name.is_empty() && name.len() <= MAX_NAME_CLAIM_BYTES)
        .map(str::to_owned)
}

fn email_of(claims: &Map<String, Value>, trust: EmailTrust) -> Option<String> {
    let trusted = match trust {
        EmailTrust::Claim => claims.get("email_verified") == Some(&Value::Bool(true)),
        EmailTrust::None => false,
    };
    if !trusted {
        return None;
    }
    let email = claims.get("email").and_then(Value::as_str)?;
    NormalizedEmail::parse(email)
        .ok()
        .map(|email| email.as_str().to_owned())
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
    pub tenancy: Tenancy,
    /// The claim that names the member's role, if the provider sends one.
    pub role_claim: Option<String>,
    /// The role value that means admin. Anything else is member.
    pub admin_role: String,
    pub name_claims: Vec<String>,
    pub email_trust: EmailTrust,
    /// Scopes clients ask for; `openid` is always added.
    pub scopes: Vec<String>,
    /// Extra authorize parameters the provider needs (the organization to
    /// sign in to, for example).
    pub authorize_parameters: Vec<(String, String)>,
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
        if let Some(raw_nbf) = claims.get("nbf") {
            let nbf = raw_nbf.as_u64().ok_or(invalid)?;
            if nbf > now.saturating_add(SKEW_SECONDS) {
                return Err(invalid);
            }
        }
        let issued_at = number("iat").ok_or(invalid)?;
        if issued_at > now.saturating_add(SKEW_SECONDS) {
            return Err(invalid);
        }
        let subject = text("sub")
            .filter(|sub| !sub.is_empty() && sub.len() <= 256)
            .ok_or(invalid)?;
        let organization = match &self.settings.tenancy {
            Tenancy::Claim { name, value } => {
                if text(name) != Some(value.as_str()) {
                    return Err(invalid);
                }
                value
            }
            Tenancy::WholeIssuer { organization } => organization,
        };
        let role = role_of(
            self.settings
                .role_claim
                .as_ref()
                .and_then(|claim| claims.get(claim)),
            &self.settings.admin_role,
        );
        Ok(ExternalIdentity {
            issuer: self.settings.issuer.clone(),
            subject: subject.to_owned(),
            organization: organization.clone(),
            role,
            profile: ExternalProfile {
                display_name: name_of(claims, &self.settings.name_claims),
                email: email_of(claims, self.settings.email_trust),
            },
            issued_at,
            expires_at,
        })
    }

    pub async fn verify_id_token_with_nonce(
        &self,
        token: &str,
        expected_nonce: &str,
        max_age_seconds: u64,
        now: u64,
    ) -> Result<ExternalIdentity, AccessError> {
        let unverified = jwt::split(token.as_bytes()).ok_or(AccessError::InvalidCredential)?;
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
        if claims.get("nonce").and_then(Value::as_str) != Some(expected_nonce) {
            return Err(AccessError::InvalidCredential);
        }
        let identity = self.identity(&claims, now)?;
        if now > identity.issued_at.saturating_add(max_age_seconds) {
            return Err(AccessError::InvalidCredential);
        }
        Ok(identity)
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
