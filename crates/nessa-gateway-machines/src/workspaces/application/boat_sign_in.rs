use super::workspaces::{Settings, Workspaces};
use crate::workspaces::domain::{BoatConnection, BoatGrant, Cloud, CloudConnection, Failure};
use async_trait::async_trait;
use base64::Engine as _;
use nessa_telemetry::Run;
use sha2::Digest as _;
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;
use tokio::sync::oneshot;
use zeroize::Zeroizing;

pub const SIGN_IN_DEADLINE: Duration = Duration::from_secs(10 * 60);
pub const RENEW_MARGIN_MS: u64 = 5 * 60 * 1000;

pub struct BoatTokens {
    pub access: Zeroizing<String>,
    pub refresh: Zeroizing<String>,
    pub expires_in: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrantFailure {
    Refused,
    Rejected,
    Unreachable,
}

#[async_trait]
pub trait BoatAuthorization: Send + Sync {
    fn authorize_url(&self, redirect_uri: &str, state: &str, challenge: &str) -> Option<String>;
    fn issuer(&self) -> String;
    async fn exchange(
        &self,
        code: &str,
        redirect_uri: &str,
        verifier: &str,
    ) -> Result<BoatTokens, GrantFailure>;
    async fn refresh(&self, refresh: &str) -> Result<BoatTokens, GrantFailure>;
    async fn revoke(&self, refresh: &str);
    async fn login(&self, access: &str) -> Result<String, GrantFailure>;
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CallbackQuery {
    pub code: Option<String>,
    pub state: Option<String>,
    pub iss: Option<String>,
    pub error: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallbackPage {
    Connected,
    Failed,
}

#[async_trait]
pub trait SignInCallbacks: Send + Sync {
    async fn open(&self) -> std::io::Result<Box<dyn PendingCallback>>;
}
#[async_trait]
pub trait PendingCallback: Send {
    fn redirect_uri(&self) -> String;
    async fn arrived(&mut self) -> Option<(CallbackQuery, oneshot::Sender<CallbackPage>)>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SignInFailure {
    Denied,
    Expired,
    Rejected,
    Unreachable,
    Saving(Failure),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SignInState {
    Idle,
    Waiting { url: String },
    Failed(SignInFailure),
}

struct Attempt {
    id: u64,
    state: SignInState,
    task: Option<tokio::task::AbortHandle>,
    saving: bool,
}

pub struct BoatSignIn {
    oauth: Arc<dyn BoatAuthorization>,
    callbacks: Arc<dyn SignInCallbacks>,
    workspaces: Workspaces,
    deadline: Duration,
    attempt: Arc<StdMutex<Attempt>>,
}

impl BoatSignIn {
    pub fn new(
        oauth: Arc<dyn BoatAuthorization>,
        callbacks: Arc<dyn SignInCallbacks>,
        workspaces: Workspaces,
    ) -> Self {
        Self {
            oauth,
            callbacks,
            workspaces,
            deadline: SIGN_IN_DEADLINE,
            attempt: Arc::new(StdMutex::new(Attempt {
                id: 0,
                state: SignInState::Idle,
                task: None,
                saving: false,
            })),
        }
    }
    pub fn with_deadline(mut self, deadline: Duration) -> Self {
        self.deadline = deadline;
        self
    }
    pub fn available(&self) -> bool {
        self.oauth
            .authorize_url("http://localhost/", "s", "c")
            .is_some()
    }
    pub fn state(&self) -> SignInState {
        lock(&self.attempt).state.clone()
    }
    pub fn cancel(&self) {
        let mut attempt = lock(&self.attempt);
        if attempt.saving {
            return;
        }
        if let Some(task) = attempt.task.take() {
            task.abort();
        }
        attempt.id += 1;
        attempt.state = SignInState::Idle;
    }

    pub async fn start(&self) -> Result<String, Failure> {
        if !self.available() {
            return Err(Failure::NotConfigured);
        }
        self.workspaces
            .settings(Cloud::Boat)
            .ok_or(Failure::NotConfigured)?
            .generation()?;
        let mut pending = self.callbacks.open().await.map_err(|_| Failure::Provider)?;
        let redirect = pending.redirect_uri();
        let state = random_text(24)?;
        let verifier = Zeroizing::new(random_text(48)?);
        let challenge = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .encode(sha2::Sha256::digest(verifier.as_bytes()));
        let url = self
            .oauth
            .authorize_url(&redirect, &state, &challenge)
            .ok_or(Failure::NotConfigured)?;
        let mut attempt = lock(&self.attempt);
        if let Some(task) = attempt.task.take() {
            task.abort();
        }
        attempt.id += 1;
        attempt.saving = false;
        let id = attempt.id;
        attempt.state = SignInState::Waiting { url: url.clone() };
        let shared = self.attempt.clone();
        let oauth = self.oauth.clone();
        let workspaces = self.workspaces.clone();
        let deadline = self.deadline;
        let commit = {
            let shared = shared.clone();
            move || {
                let mut attempt = lock(&shared);
                if attempt.id != id {
                    return false;
                }
                attempt.task = None;
                attempt.saving = true;
                true
            }
        };
        let task = tokio::spawn(Run::here().carry(async move {
            let outcome = wait(
                &mut *pending,
                &*oauth,
                &workspaces,
                &redirect,
                &state,
                &verifier,
                &commit,
                nessa_timer::clock::now() + deadline,
            )
            .await;
            let mut attempt = lock(&shared);
            if attempt.id == id {
                attempt.task = None;
                attempt.saving = false;
                attempt.state = match outcome {
                    Ok(()) => SignInState::Idle,
                    Err(failure) => SignInState::Failed(failure),
                };
            }
        }));
        attempt.task = Some(task.abort_handle());
        Ok(url)
    }
}

#[allow(clippy::too_many_arguments)]
async fn wait(
    pending: &mut dyn PendingCallback,
    oauth: &dyn BoatAuthorization,
    workspaces: &Workspaces,
    redirect: &str,
    state: &str,
    verifier: &str,
    commit: &(dyn Fn() -> bool + Send + Sync),
    until: nessa_timer::clock::Instant,
) -> Result<(), SignInFailure> {
    loop {
        let Ok(arrived) = nessa_timer::clock::timeout_at(until, pending.arrived()).await else {
            return Err(SignInFailure::Expired);
        };
        let Some((query, page)) = arrived else {
            return Err(SignInFailure::Unreachable);
        };
        if query.state.as_deref() != Some(state) {
            let _ = page.send(CallbackPage::Failed);
            continue;
        }
        let outcome = finish(query, oauth, workspaces, redirect, verifier, commit).await;
        let _ = page.send(if outcome.is_ok() {
            CallbackPage::Connected
        } else {
            CallbackPage::Failed
        });
        return outcome;
    }
}

async fn finish(
    query: CallbackQuery,
    oauth: &dyn BoatAuthorization,
    workspaces: &Workspaces,
    redirect: &str,
    verifier: &str,
    commit: &(dyn Fn() -> bool + Send + Sync),
) -> Result<(), SignInFailure> {
    if query.iss.as_deref() != Some(oauth.issuer().as_str()) {
        return Err(SignInFailure::Rejected);
    }
    match (query.error.as_deref(), query.code) {
        (Some("access_denied"), _) => Err(SignInFailure::Denied),
        (None, Some(code)) if !code.is_empty() => {
            let tokens = oauth
                .exchange(&code, redirect, verifier)
                .await
                .map_err(|_| SignInFailure::Unreachable)?;
            let saved = async {
                let login = oauth
                    .login(&tokens.access)
                    .await
                    .map_err(|_| SignInFailure::Unreachable)?;
                if !commit() {
                    return Err(SignInFailure::Expired);
                }
                workspaces
                    .save_signed_in(&tokens, login, now_ms())
                    .await
                    .map_err(SignInFailure::Saving)
            }
            .await;
            if saved.is_err() {
                oauth.revoke(&tokens.refresh).await;
            }
            saved
        }
        _ => Err(SignInFailure::Rejected),
    }
}

pub struct RenewedBoatSettings {
    inner: Arc<dyn Settings>,
    oauth: Arc<dyn BoatAuthorization>,
    now_ms: Arc<dyn Fn() -> u64 + Send + Sync>,
    renewing: tokio::sync::Mutex<Option<Unsaved>>,
}
struct Unsaved {
    replaced: Zeroizing<Vec<u8>>,
    connection: BoatConnection,
}

impl RenewedBoatSettings {
    pub fn new(inner: Arc<dyn Settings>, oauth: Arc<dyn BoatAuthorization>) -> Self {
        Self::with_clock(inner, oauth, Arc::new(now_ms))
    }
    pub fn with_clock(
        inner: Arc<dyn Settings>,
        oauth: Arc<dyn BoatAuthorization>,
        now_ms: Arc<dyn Fn() -> u64 + Send + Sync>,
    ) -> Self {
        Self {
            inner,
            oauth,
            now_ms,
            renewing: tokio::sync::Mutex::new(None),
        }
    }

    async fn current(&self) -> Result<CloudConnection, Failure> {
        let mut unsaved = self.renewing.lock().await;
        let mut generation = self.inner.generation()?;
        let stored = self.inner.read().await?;
        let CloudConnection::Boat(stored) = stored else {
            return Ok(stored);
        };
        let Some(grant) = stored.grant.clone() else {
            *unsaved = None;
            return Ok(CloudConnection::Boat(stored));
        };
        let mut in_vault = Zeroizing::new(grant.refresh.as_slice().to_vec());
        let mut current = stored;
        if let Some(held) = unsaved.take() {
            if held.replaced.as_slice() == grant.refresh.as_slice() {
                current = held.connection.clone();
                match self
                    .inner
                    .save(generation, CloudConnection::Boat(current.clone()))
                    .await
                {
                    Ok(()) => {
                        generation = self.inner.generation()?;
                        if let Some(saved) = current.grant.as_ref() {
                            in_vault = Zeroizing::new(saved.refresh.as_slice().to_vec());
                        }
                    }
                    Err(_) => *unsaved = Some(held),
                }
            }
        }
        let grant = current.grant.clone().ok_or(Failure::Storage)?;
        let now = (self.now_ms)();
        if !grant.due(now, RENEW_MARGIN_MS) {
            return Ok(CloudConnection::Boat(current));
        }
        let refresh =
            std::str::from_utf8(grant.refresh.as_slice()).map_err(|_| Failure::Storage)?;
        match self.oauth.refresh(refresh).await {
            Ok(tokens) => {
                let renewed = signed_in(&current, &tokens, grant.login.clone(), now)?;
                *unsaved = match self
                    .inner
                    .save(generation, CloudConnection::Boat(renewed.clone()))
                    .await
                {
                    Ok(()) => None,
                    Err(_) => Some(Unsaved {
                        replaced: in_vault,
                        connection: renewed.clone(),
                    }),
                };
                Ok(CloudConnection::Boat(renewed))
            }
            Err(GrantFailure::Refused) => {
                tracing::warn!(
                    target: "nessa_server::workspaces::boat",
                    "Boat refused the saved sign-in; it was removed"
                );
                *unsaved = None;
                self.inner.clear().await?;
                Err(Failure::NotConfigured)
            }
            Err(_) if !grant.due(now, 0) => Ok(CloudConnection::Boat(current)),
            Err(_) => Err(Failure::Provider),
        }
    }
}

#[async_trait]
impl Settings for RenewedBoatSettings {
    fn generation(&self) -> Result<u64, Failure> {
        self.inner.generation()
    }
    async fn read(&self) -> Result<CloudConnection, Failure> {
        self.current().await
    }
    async fn save(&self, generation: u64, connection: CloudConnection) -> Result<(), Failure> {
        let mut unsaved = self.renewing.lock().await;
        self.inner.save(generation, connection).await?;
        *unsaved = None;
        Ok(())
    }
    async fn clear(&self) -> Result<(), Failure> {
        let mut unsaved = self.renewing.lock().await;
        let grant = match self.inner.read().await {
            Ok(CloudConnection::Boat(boat)) => boat.grant,
            _ => None,
        };
        self.inner.clear().await?;
        *unsaved = None;
        if let Some(grant) = grant {
            if let Ok(refresh) = std::str::from_utf8(grant.refresh.as_slice()) {
                self.oauth.revoke(refresh).await;
            }
        }
        Ok(())
    }
}

pub(crate) fn signed_in(
    base: &BoatConnection,
    tokens: &BoatTokens,
    login: String,
    now: u64,
) -> Result<BoatConnection, Failure> {
    let expires_at_ms = now.saturating_add(tokens.expires_in.saturating_mul(1000));
    Ok(BoatConnection::new(
        tokens.access.to_string(),
        base.environment.clone(),
        base.image.clone(),
    )?
    .with_grant(BoatGrant::new(
        tokens.refresh.to_string(),
        expires_at_ms,
        login,
    )?))
}

impl Workspaces {
    pub async fn save_signed_in(
        &self,
        tokens: &BoatTokens,
        login: String,
        now: u64,
    ) -> Result<(), Failure> {
        let image = self.image().ok_or(Failure::WorkerUnavailable)?;
        let base = BoatConnection::new(tokens.access.to_string(), "nessa".into(), image)?;
        self.save(CloudConnection::Boat(signed_in(&base, tokens, login, now)?))
            .await
    }
}

fn random_text(bytes: usize) -> Result<String, Failure> {
    let mut buffer = Zeroizing::new(vec![0u8; bytes]);
    getrandom::fill(&mut buffer).map_err(|_| Failure::Provider)?;
    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(buffer.as_slice()))
}

fn now_ms() -> u64 {
    nessa_timer::clock::wall_now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

fn lock<T>(mutex: &StdMutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}
