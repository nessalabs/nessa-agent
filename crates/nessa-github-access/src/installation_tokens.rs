use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, UNIX_EPOCH};

use async_trait::async_trait;
use nessa_timer::clock::Instant;

use crate::{
    wall_ms, GithubAppRegistry, GithubInstallationTokens, InstallationFailure,
    IssuedInstallationToken, TOKEN_MARGIN,
};
use nessa_github::application::{AppApiFailure, AppPrivateKey, GithubAppApi, InstallationFacts};

const SKEW_TOLERANCE: i64 = 30;

struct Cached {
    issued: IssuedInstallationToken,
    until: Instant,
}

#[derive(Default)]
struct Flight {
    cached: Option<Cached>,
    failed: Option<InstallationFailure>,
}

#[derive(Default)]
struct SlotState {
    flight: tokio::sync::Mutex<Flight>,
    finished: AtomicU64,
}

type Slot = Arc<SlotState>;

pub trait AppJwtSigner: Send + Sync {
    fn sign(&self, key: &AppPrivateKey, app_id: u64, now: Duration) -> Option<String>;
}

pub struct AppInstallationTokens {
    api: Arc<dyn GithubAppApi>,
    registry: Arc<dyn GithubAppRegistry>,
    signer: Arc<dyn AppJwtSigner>,
    slots: Mutex<HashMap<u64, Slot>>,
    github_ahead: Mutex<i64>,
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
            github_ahead: Mutex::new(0),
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

    async fn mint(&self, installation: u64) -> Result<Cached, InstallationFailure> {
        let sent = nessa_timer::clock::now();
        let sent_wall = wall_ms().ok_or(InstallationFailure::Unavailable)?;
        let (minted, _) = self
            .signed(|jwt| async move { self.api.installation_token(&jwt, installation).await })
            .await?;
        let lifetime = u64::try_from(minted.lifetime.as_millis())
            .map_err(|_| InstallationFailure::Unavailable)?;
        let cached = Cached {
            issued: IssuedInstallationToken {
                token: minted.token,
                expires_at_ms: sent_wall
                    .checked_add(lifetime)
                    .ok_or(InstallationFailure::Unavailable)?,
            },
            until: sent + minted.lifetime,
        };
        if usable(&cached, nessa_timer::clock::now()) {
            Ok(cached)
        } else {
            Err(InstallationFailure::Unavailable)
        }
    }

    async fn signed<T, F, Fut>(&self, call: F) -> Result<(T, u64), InstallationFailure>
    where
        F: Fn(String) -> Fut,
        Fut: std::future::Future<Output = Result<T, AppApiFailure>>,
    {
        let registration = self
            .registry
            .read()
            .await
            .map_err(|_| InstallationFailure::Unavailable)?
            .ok_or(InstallationFailure::NotRegistered)?;
        let mut retried = false;
        loop {
            let ours = nessa_timer::clock::wall_now()
                .duration_since(UNIX_EPOCH)
                .map_err(|_| InstallationFailure::Unavailable)?;
            let ahead = *self.github_ahead.lock().expect("github clock");
            let github = shifted(ours, ahead).ok_or(InstallationFailure::Unavailable)?;
            let jwt = self
                .signer
                .sign(&registration.key, registration.app_id, github)
                .ok_or(InstallationFailure::Unavailable)?;
            match call(jwt).await {
                Ok(answer) => return Ok((answer, registration.app_id)),
                Err(AppApiFailure::Unauthorized {
                    github_now: Some(github_now),
                }) if !retried => {
                    let seen = i64::try_from(github_now)
                        .ok()
                        .zip(i64::try_from(ours.as_secs()).ok())
                        .map(|(theirs, ours)| theirs - ours)
                        .ok_or(InstallationFailure::Unavailable)?;
                    if (seen - ahead).abs() <= SKEW_TOLERANCE {
                        return Err(InstallationFailure::Unavailable);
                    }
                    *self.github_ahead.lock().expect("github clock") = seen;
                    retried = true;
                }
                Err(failed) => return Err(failure(failed)),
            }
        }
    }
}

fn shifted(ours: Duration, ahead: i64) -> Option<Duration> {
    let magnitude = Duration::from_secs(ahead.unsigned_abs());
    if ahead >= 0 {
        ours.checked_add(magnitude)
    } else {
        ours.checked_sub(magnitude)
    }
}

fn failure(failure: AppApiFailure) -> InstallationFailure {
    match failure {
        AppApiFailure::NotFound => InstallationFailure::UnknownInstallation,
        AppApiFailure::Unreachable
        | AppApiFailure::Unauthorized { .. }
        | AppApiFailure::Malformed => InstallationFailure::Unavailable,
    }
}

fn usable(cached: &Cached, now: Instant) -> bool {
    cached.until >= now + TOKEN_MARGIN
        && wall_ms().is_some_and(|wall| cached.issued.usable_at(wall))
}

#[async_trait]
impl GithubInstallationTokens for AppInstallationTokens {
    async fn token(
        &self,
        installation: u64,
    ) -> Result<IssuedInstallationToken, InstallationFailure> {
        let slot = self.slot(installation);
        let seen = slot.finished.load(Ordering::SeqCst);
        let mut held = slot.flight.lock().await;
        let now = nessa_timer::clock::now();
        if let Some(cached) = held.cached.as_ref().filter(|cached| usable(cached, now)) {
            return Ok(cached.issued.clone());
        }
        if slot.finished.load(Ordering::SeqCst) != seen {
            if let Some(failed) = held.failed {
                return Err(failed);
            }
        }
        held.cached = None;
        let minted = self.mint(installation).await;
        held.failed = minted.as_ref().err().copied();
        slot.finished.fetch_add(1, Ordering::SeqCst);
        let cached = minted?;
        let issued = cached.issued.clone();
        held.cached = Some(cached);
        Ok(issued)
    }

    async fn installation(
        &self,
        installation: u64,
    ) -> Result<InstallationFacts, InstallationFailure> {
        let (facts, registration_app) = self
            .signed(|jwt| async move { self.api.installation(&jwt, installation).await })
            .await?;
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
