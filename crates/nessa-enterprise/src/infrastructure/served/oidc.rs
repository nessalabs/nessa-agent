use crate::application::{AdminSessions, SessionRefused};
use crate::domain::{Binding, IdentitySource, Subject};
use async_trait::async_trait;
use nessa_auth::adapters::oidc::jwt::{self, Jwk};
use nessa_auth::adapters::oidc::JsonFetch;
use nessa_auth::adapters::provider_json;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::sync::Arc;
use tokio::sync::Mutex;

const SKEW_SECONDS: u64 = 60;
const MAX_IAT_AGE_SECONDS: u64 = 600;
const KEY_REFRESH_SECONDS: u64 = 30;
const KEY_MAX_AGE_SECONDS: u64 = 300;
const MAX_DISCOVERY_BYTES: usize = 64 * 1024;
const MAX_JWKS_BYTES: usize = 256 * 1024;

#[derive(Default)]
struct CachedKeys {
    keys: Vec<Jwk>,
    fetched_at_secs: Option<u64>,
}

pub struct OidcAdminSessions {
    fetch: Arc<dyn JsonFetch>,
    cache: Mutex<BTreeMap<String, CachedKeys>>,
}

impl OidcAdminSessions {
    pub fn new(fetch: Arc<dyn JsonFetch>) -> Self {
        Self {
            fetch,
            cache: Mutex::new(BTreeMap::new()),
        }
    }

    async fn fetch_jwks(&self, issuer: &str) -> Result<Vec<Jwk>, SessionRefused> {
        let discovery_url = format!(
            "{}/.well-known/openid-configuration",
            issuer.trim_end_matches('/')
        );
        let bytes = self
            .fetch
            .get(&discovery_url)
            .await
            .map_err(|_| SessionRefused::Unavailable)?;
        if bytes.len() > MAX_DISCOVERY_BYTES {
            return Err(SessionRefused::Unavailable);
        }
        let doc = provider_json::decode(&bytes).ok_or(SessionRefused::Unavailable)?;
        let Some(object) = doc.as_object() else {
            return Err(SessionRefused::Unavailable);
        };
        if object.get("issuer").and_then(Value::as_str) != Some(issuer) {
            return Err(SessionRefused::Unavailable);
        }
        let Some(jwks_uri) = object.get("jwks_uri").and_then(Value::as_str) else {
            return Err(SessionRefused::Unavailable);
        };
        let jwks_bytes = self
            .fetch
            .get(jwks_uri)
            .await
            .map_err(|_| SessionRefused::Unavailable)?;
        if jwks_bytes.len() > MAX_JWKS_BYTES {
            return Err(SessionRefused::Unavailable);
        }
        jwt::parse_jwks(&jwks_bytes).ok_or(SessionRefused::Unavailable)
    }

    async fn keys_for(
        &self,
        issuer: &str,
        kid: Option<&str>,
        now_secs: u64,
    ) -> Result<Vec<Jwk>, SessionRefused> {
        let mut guard = self.cache.lock().await;
        let entry = guard.entry(issuer.to_owned()).or_default();
        let stale = entry
            .fetched_at_secs
            .is_none_or(|at| now_secs.saturating_sub(at) >= KEY_MAX_AGE_SECONDS);
        let unknown_kid = kid.is_some_and(|want| {
            !entry
                .keys
                .iter()
                .any(|key| key.kid.as_deref() == Some(want))
        });
        let can_refresh = entry
            .fetched_at_secs
            .is_none_or(|at| now_secs.saturating_sub(at) >= KEY_REFRESH_SECONDS);
        if stale || (unknown_kid && can_refresh) {
            drop(guard);
            let fresh = self.fetch_jwks(issuer).await?;
            let mut guard = self.cache.lock().await;
            let entry = guard.entry(issuer.to_owned()).or_default();
            if entry.fetched_at_secs.is_none_or(|at| now_secs >= at) {
                entry.keys = fresh;
                entry.fetched_at_secs = Some(now_secs);
            }
            return Ok(entry.keys.clone());
        }
        Ok(entry.keys.clone())
    }
}

fn audience_matches(claims: &Map<String, Value>, client: &str) -> bool {
    if let Some(azp) = claims.get("azp") {
        if azp.as_str() != Some(client) {
            return false;
        }
    }
    match claims.get("aud") {
        Some(Value::String(one)) => one == client,
        Some(Value::Array(many)) => {
            let contains = many.iter().any(|entry| entry.as_str() == Some(client));
            if !contains {
                return false;
            }
            if many.len() > 1 {
                claims.get("azp").and_then(Value::as_str) == Some(client)
            } else {
                true
            }
        }
        _ => false,
    }
}

fn check_claims(
    claims: &Map<String, Value>,
    source: &IdentitySource,
    expected_nonce: &str,
    now_secs: u64,
) -> Result<Binding, SessionRefused> {
    if claims.get("iss").and_then(Value::as_str) != Some(source.issuer.as_str()) {
        return Err(SessionRefused::Invalid);
    }
    if !audience_matches(claims, source.client.as_str()) {
        return Err(SessionRefused::Invalid);
    }
    let Some(exp) = claims.get("exp").and_then(Value::as_u64) else {
        return Err(SessionRefused::Invalid);
    };
    if now_secs >= exp {
        return Err(SessionRefused::Invalid);
    }
    let Some(iat) = claims.get("iat").and_then(Value::as_u64) else {
        return Err(SessionRefused::Invalid);
    };
    if iat > now_secs.saturating_add(SKEW_SECONDS) {
        return Err(SessionRefused::Invalid);
    }
    if now_secs.saturating_sub(iat) > MAX_IAT_AGE_SECONDS {
        return Err(SessionRefused::Invalid);
    }
    if let Some(raw_nbf) = claims.get("nbf") {
        let Some(nbf) = raw_nbf.as_u64() else {
            return Err(SessionRefused::Invalid);
        };
        if nbf > now_secs.saturating_add(SKEW_SECONDS) {
            return Err(SessionRefused::Invalid);
        }
    }
    if claims.get("nonce").and_then(Value::as_str) != Some(expected_nonce) {
        return Err(SessionRefused::Invalid);
    }
    let Some(sub) = claims.get("sub").and_then(Value::as_str) else {
        return Err(SessionRefused::Invalid);
    };
    let subject = Subject::new(sub).map_err(|_| SessionRefused::Invalid)?;
    Ok(Binding {
        issuer: source.issuer.clone(),
        client: source.client.clone(),
        subject,
    })
}

fn select_key<'a>(keys: &'a [Jwk], kid: Option<&str>) -> Option<&'a Jwk> {
    match kid {
        Some(want) => keys.iter().find(|key| key.kid.as_deref() == Some(want)),
        None if keys.len() == 1 => keys.first(),
        None => None,
    }
}

#[async_trait]
impl AdminSessions for OidcAdminSessions {
    async fn verify(
        &self,
        source: &IdentitySource,
        token: &str,
        expected_nonce: &str,
        now_ms: u64,
    ) -> Result<Binding, SessionRefused> {
        let now_secs = now_ms / 1_000;
        let Some(unverified) = jwt::split(token.as_bytes()) else {
            return Err(SessionRefused::Invalid);
        };
        let keys = self
            .keys_for(source.issuer.as_str(), unverified.kid.as_deref(), now_secs)
            .await?;
        let Some(key) = select_key(&keys, unverified.kid.as_deref()) else {
            return Err(SessionRefused::Invalid);
        };
        let Some(claims) = unverified.verify(&key.key) else {
            return Err(SessionRefused::Invalid);
        };
        check_claims(&claims, source, expected_nonce, now_secs)
    }
}
