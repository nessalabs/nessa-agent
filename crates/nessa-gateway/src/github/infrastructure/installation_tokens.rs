use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, UNIX_EPOCH};

use async_trait::async_trait;
use base64::Engine;
use ring::rand::SystemRandom;
use ring::signature::{RsaKeyPair, RSA_PKCS1_SHA256};
use tokio::time::Instant;

use crate::github::application::{
    AppApiFailure, AppPrivateKey, GithubAppApi, GithubAppRegistry, GithubInstallationTokens,
    InstallationFacts, InstallationFailure, IssuedInstallationToken, TOKEN_MARGIN,
};
use crate::github::domain::AccessToken;

const JWT_BACKDATE: Duration = Duration::from_secs(60);
const JWT_LIFETIME: Duration = Duration::from_secs(9 * 60);

struct Cached {
    token: AccessToken,
    until: Instant,
    expires_at_ms: u64,
}

type Slot = Arc<tokio::sync::Mutex<Option<Cached>>>;

pub trait AppJwtSigner: Send + Sync {
    fn sign(&self, key: &AppPrivateKey, app_id: u64, now: Duration) -> Option<String>;
}

pub struct RsaAppJwt;

impl AppJwtSigner for RsaAppJwt {
    fn sign(&self, key: &AppPrivateKey, app_id: u64, now: Duration) -> Option<String> {
        app_jwt(key, app_id, now)
    }
}

pub struct AppInstallationTokens {
    api: Arc<dyn GithubAppApi>,
    registry: Arc<dyn GithubAppRegistry>,
    signer: Arc<dyn AppJwtSigner>,
    slots: Mutex<HashMap<u64, Slot>>,
}

impl AppInstallationTokens {
    pub fn new(
        api: Arc<dyn GithubAppApi>,
        registry: Arc<dyn GithubAppRegistry>,
        signer: Arc<dyn AppJwtSigner>,
    ) -> Self {
        Self {
            api,
            registry,
            signer,
            slots: Mutex::new(HashMap::new()),
        }
    }

    fn slot(&self, installation: u64) -> Slot {
        self.slots
            .lock()
            .expect("installation token slots")
            .entry(installation)
            .or_default()
            .clone()
    }

    async fn jwt(&self) -> Result<(String, u64), InstallationFailure> {
        let registration = self
            .registry
            .read()
            .await
            .map_err(|_| InstallationFailure::Unavailable)?
            .ok_or(InstallationFailure::NotRegistered)?;
        let now = nessa_timer::clock::wall_now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| InstallationFailure::Unavailable)?;
        self.signer
            .sign(&registration.key, registration.app_id, now)
            .map(|jwt| (jwt, registration.app_id))
            .ok_or(InstallationFailure::Unavailable)
    }
}

fn failure(failure: AppApiFailure) -> InstallationFailure {
    match failure {
        AppApiFailure::NotFound => InstallationFailure::UnknownInstallation,
        AppApiFailure::Unreachable | AppApiFailure::Unauthorized | AppApiFailure::Malformed => {
            InstallationFailure::Unavailable
        }
    }
}

fn usable(cached: &Cached, now: Instant) -> bool {
    cached.until >= now + TOKEN_MARGIN
}

#[async_trait]
impl GithubInstallationTokens for AppInstallationTokens {
    async fn token(
        &self,
        installation: u64,
    ) -> Result<IssuedInstallationToken, InstallationFailure> {
        let slot = self.slot(installation);
        let mut held = slot.lock().await;
        let now = nessa_timer::clock::now();
        if let Some(cached) = held.as_ref().filter(|cached| usable(cached, now)) {
            return Ok(IssuedInstallationToken {
                token: cached.token.clone(),
                expires_at_ms: cached.expires_at_ms,
            });
        }
        *held = None;
        let (jwt, _) = self.jwt().await?;
        let minted = self
            .api
            .installation_token(&jwt, installation)
            .await
            .map_err(failure)?;
        let now = nessa_timer::clock::now();
        let wall = nessa_timer::clock::wall_now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| InstallationFailure::Unavailable)?;
        let cached = Cached {
            token: minted.token,
            until: now + minted.lifetime,
            expires_at_ms: u64::try_from((wall + minted.lifetime).as_millis())
                .map_err(|_| InstallationFailure::Unavailable)?,
        };
        if !usable(&cached, now) {
            return Err(InstallationFailure::Unavailable);
        }
        let issued = IssuedInstallationToken {
            token: cached.token.clone(),
            expires_at_ms: cached.expires_at_ms,
        };
        *held = Some(cached);
        Ok(issued)
    }

    async fn installation(
        &self,
        installation: u64,
    ) -> Result<InstallationFacts, InstallationFailure> {
        let (jwt, registration_app) = self.jwt().await?;
        let facts = self
            .api
            .installation(&jwt, installation)
            .await
            .map_err(failure)?;
        if facts.app_id != registration_app {
            return Err(InstallationFailure::UnknownInstallation);
        }
        Ok(facts)
    }

    fn forget(&self, installation: u64) {
        self.slots
            .lock()
            .expect("installation token slots")
            .remove(&installation);
    }
}

fn app_jwt(key: &AppPrivateKey, app_id: u64, now: Duration) -> Option<String> {
    let pair = key_pair(key.expose())?;
    let engine = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let header = engine.encode(br#"{"alg":"RS256","typ":"JWT"}"#);
    let issued = now.checked_sub(JWT_BACKDATE)?.as_secs();
    let expires = (now + JWT_LIFETIME).as_secs();
    let claims = engine.encode(format!(
        r#"{{"iat":{issued},"exp":{expires},"iss":"{app_id}"}}"#
    ));
    let signed = format!("{header}.{claims}");
    let mut signature = vec![0; pair.public().modulus_len()];
    pair.sign(
        &RSA_PKCS1_SHA256,
        &SystemRandom::new(),
        signed.as_bytes(),
        &mut signature,
    )
    .ok()?;
    Some(format!("{signed}.{}", engine.encode(signature)))
}

fn key_pair(pem: &str) -> Option<RsaKeyPair> {
    let (label, der) = pem_block(pem)?;
    match label.as_str() {
        "RSA PRIVATE KEY" => RsaKeyPair::from_der(&der).ok(),
        "PRIVATE KEY" => RsaKeyPair::from_pkcs8(&der).ok(),
        _ => None,
    }
}

fn pem_block(pem: &str) -> Option<(String, Vec<u8>)> {
    let mut lines = pem.lines().map(str::trim).filter(|line| !line.is_empty());
    let label = lines
        .next()?
        .strip_prefix("-----BEGIN ")?
        .strip_suffix("-----")?
        .to_owned();
    let end = format!("-----END {label}-----");
    let mut body = String::new();
    for line in lines.by_ref() {
        if line == end {
            return base64::engine::general_purpose::STANDARD
                .decode(body)
                .ok()
                .map(|der| (label, der));
        }
        body.push_str(line);
    }
    None
}
