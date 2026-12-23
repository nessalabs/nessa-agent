//! The one GitHub sign-in this gateway holds, and every change to it.
//!
//! All state changes serialize within their captured vault generation. A new
//! generation never waits for a departed generation's provider request. Cached state and storage work carry
//! their immutable vault generation. One compare-and-publish boundary admits
//! cache changes, and terminal operations take ownership before awaiting audit.
//! The ordering tables are in `docs/design/github-connect.md` and ADR 1152.
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use crate::Tasks;
use serde_json::Value;
use tokio::{sync::watch, task::AbortHandle};
use uuid::Uuid;

use super::budget::{GithubBudget, GithubRead};
#[cfg(any(unix, test))]
use super::ports::StoreUnavailable;
use super::ports::{
    AuditUnavailable, EndCause, GithubAccess, GithubAudit, GithubAuditEvent, GithubAuditRecord,
    GithubCaller, GithubTokenStore,
};
use nessa_github::application::{
    account_step, poll_step, AccountStep, ApiFailure, DeviceCode, GithubApi, GithubReadFailure,
    PollStep,
};
use nessa_github::domain::{
    AccessToken, ConnectEnd, GithubAccount, GithubReadKind, GithubRepository, GithubSignIn,
    GithubStatus, GithubUserRead, GithubWriteKind,
};
use nessa_timer::{within, Moment, Timer};

/// Why a change was not made as asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GithubError {
    /// GitHub could not be reached to ask for a code. Nothing changed.
    Unreachable,
    /// GitHub refused the app. Nothing changed.
    Rejected,
    /// The token could not be deleted; the sign-in is still kept.
    StoreUnavailable,
    /// A record could not be kept. Before a change, nothing changed; after a
    /// sign-out's token was deleted, it is deleted (read the status again).
    AuditUnavailable,
}

/// A repository read could not return a GitHub answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GithubReadError {
    /// Nessa holds no connected GitHub sign-in at this call.
    NotConnected,
    /// The caller stopped the read or dropped its cancellation sender.
    Cancelled,
    /// GitHub or its response refused the bounded read.
    Api(GithubReadFailure),
}

#[derive(Clone, Debug, PartialEq)]
pub struct GithubWriteOutcome {
    pub value: Value,
    pub created: bool,
}

/// The sign-in, and what changes it.
#[derive(Clone, Debug)]
pub struct GithubLease {
    generation: u64,
    serial: u64,
    pub account: GithubAccount,
    pub token: AccessToken,
}

impl GithubLease {
    #[cfg(feature = "test-support")]
    pub fn for_tests(account: GithubAccount, token: AccessToken) -> Self {
        Self {
            generation: 1,
            serial: 1,
            account,
            token,
        }
    }
}

#[derive(Clone, Debug)]
pub enum Renewed {
    Valid,
    Refreshed(GithubLease),
    Gone,
    Unknown,
}

pub struct GithubConnections {
    inner: Arc<Inner>,
}

#[derive(Clone)]
struct GenerationGate {
    changes: Arc<tokio::sync::RwLock<()>>,
    refresh: Arc<tokio::sync::Mutex<()>>,
}

struct Inner {
    access: Arc<dyn GithubAccess>,
    api: Arc<dyn GithubApi>,
    store: Arc<dyn GithubTokenStore>,
    audit: Arc<dyn GithubAudit>,
    timer: Arc<dyn Timer>,
    tasks: Arc<dyn Tasks>,
    changes: Mutex<Option<(u64, GenerationGate)>>,
    sign_ins: AtomicU64,
    state: Mutex<State>,
    budget: GithubBudget,
}

enum State {
    SignedOut {
        last: Option<ConnectEnd>,
        /// The end named in `last` is not in the audit.
        unrecorded: bool,
    },
    Connecting(Attempt),
    /// Completion owns the terminal operation; this immutable projection keeps
    /// status pending until both durable receipts arrive. It owns no poll task.
    Saving {
        generation: u64,
        user_code: String,
        verification_uri: String,
        expires_at: Moment,
    },
    Connected {
        generation: u64,
        serial: u64,
        sign_in: GithubSignIn,
        /// A failed sign-out of it is not in the audit.
        unrecorded: bool,
    },
}

impl State {
    fn generation(&self) -> Option<u64> {
        match self {
            Self::SignedOut { .. } => None,
            Self::Connecting(attempt) => Some(attempt.generation),
            Self::Saving { generation, .. } | Self::Connected { generation, .. } => {
                Some(*generation)
            }
        }
    }
    /// Signed out, with the end of the latest attempt (if any) on record.
    fn signed_out(last: Option<ConnectEnd>) -> Self {
        Self::SignedOut {
            last,
            unrecorded: false,
        }
    }
}

struct Attempt {
    generation: u64,
    operation_id: String,
    caller: GithubCaller,
    user_code: String,
    verification_uri: String,
    expires_at: Moment,
    poll: AbortHandle,
}

impl GithubConnections {
    /// The sign-in kept from an earlier run, or none. A store that cannot be
    /// read is signed out, and says so. Only the Unix composition runs
    /// agents, so only it builds one.
    #[cfg(any(unix, test))]
    pub async fn load(
        api: Arc<dyn GithubApi>,
        access: Arc<dyn GithubAccess>,
        store: Arc<dyn GithubTokenStore>,
        audit: Arc<dyn GithubAudit>,
        timer: Arc<dyn Timer>,
        tasks: Arc<dyn Tasks>,
    ) -> Self {
        let generation = access.generation();
        // The plaintext file is not the store. Remove it before asking whether
        // the vault is unlocked, and do not read it. A failed delete is the
        // startup result; it is not a clean signed-out.
        let saved = if store.discard_plaintext().await.is_err() {
            tracing::error!("the plaintext GitHub sign-in could not be removed");
            Err(StoreUnavailable)
        } else {
            match generation {
                Some(generation) => store.load(generation).await,
                None => Ok(None),
            }
        };
        let state = match saved {
            Ok(Some(sign_in)) if generation.is_some() && access.generation() == generation => {
                State::Connected {
                    generation: generation.expect("checked above"),
                    serial: 1,
                    sign_in,
                    unrecorded: false,
                }
            }
            Ok(_) => State::signed_out(None),
            Err(_) => {
                tracing::error!("the GitHub sign-in could not be read; signed out this run");
                State::signed_out(Some(ConnectEnd::StoreUnavailable))
            }
        };
        Self {
            inner: Arc::new(Inner {
                access,
                api,
                store,
                audit,
                timer,
                tasks,
                changes: Mutex::new(None),
                sign_ins: AtomicU64::new(1),
                state: Mutex::new(state),
                budget: GithubBudget::default(),
            }),
        }
    }

    /// Which sign-in is in use, new for every sign-in this run, and its
    /// GitHub account; `None` when there is none. A read made under one is
    /// not shown under another.
    pub fn signed_in(&self) -> Option<(u64, u64)> {
        match &*self.inner.state.lock().unwrap() {
            State::Connected {
                generation,
                serial,
                sign_in,
                ..
            } if self.inner.access.generation() == Some(*generation) => {
                Some((*serial, sign_in.account.id))
            }
            _ => None,
        }
    }

    /// Project current state, retiring a stale cache first. Retirement may perform
    /// one blocking cleanup audit when a pending sign-in belongs to an old vault.
    pub fn status(&self) -> GithubStatus {
        self.inner.status()
    }

    /// Project a token only from the current unlock generation. Like `status`,
    /// this can perform one blocking stale-attempt cleanup audit.
    pub fn token(&self) -> Option<AccessToken> {
        self.account_token().map(|(_, token)| token)
    }

    pub fn account_token(&self) -> Option<(GithubAccount, AccessToken)> {
        self.lease().map(|lease| (lease.account, lease.token))
    }

    pub fn lease(&self) -> Option<GithubLease> {
        if self.inner.retire_stale().is_err() {
            tracing::error!("GitHub vault cleanup audit failed");
        }
        let state = self.inner.state.lock().unwrap();
        if state.generation() != self.inner.access.generation() {
            return None;
        }
        match &*state {
            State::Connected {
                generation,
                serial,
                sign_in,
                ..
            } => Some(GithubLease {
                generation: *generation,
                serial: *serial,
                account: sign_in.account.clone(),
                token: sign_in.token.clone(),
            }),
            _ => None,
        }
    }

    pub fn holds(&self, lease: &GithubLease) -> bool {
        self.inner
            .current_token(lease.generation, Some(lease.serial))
            .is_ok()
    }

    pub async fn renew(&self, lease: &GithubLease) -> Renewed {
        let Ok((_, held)) = self
            .inner
            .current_token(lease.generation, Some(lease.serial))
        else {
            return Renewed::Gone;
        };
        if held != lease.token {
            return self.renewed(lease);
        }
        let checked = self.read_user(GithubUserRead::Installations).await;
        if !self.holds(lease) {
            return Renewed::Gone;
        }
        match checked {
            Ok(_) => self.renewed(lease),
            Err(GithubReadError::NotConnected)
            | Err(GithubReadError::Api(GithubReadFailure::Unauthorized)) => Renewed::Gone,
            Err(_) => Renewed::Unknown,
        }
    }

    fn renewed(&self, lease: &GithubLease) -> Renewed {
        match self.lease() {
            Some(fresh) if fresh.generation == lease.generation && fresh.serial == lease.serial => {
                if fresh.token == lease.token {
                    Renewed::Valid
                } else {
                    Renewed::Refreshed(fresh)
                }
            }
            _ => Renewed::Gone,
        }
    }

    /// Read one resource within the vault generation that admitted this call.
    /// The generation's change gate orders local reads before Disconnect.
    /// Cancellation drops the lock wait or HTTP future; a sent GET may already
    /// have reached GitHub. See the read ordering table in `github-connect.md`
    /// and `tests/github/reads.rs` plus `read_http.rs` for forced interleavings.
    pub async fn read_repository(
        &self,
        repository: &GithubRepository,
        kind: GithubReadKind,
        stop: watch::Receiver<bool>,
    ) -> Result<Value, GithubReadError> {
        self.read_dated(repository, kind, stop)
            .await
            .map(|read| read.value)
    }

    pub async fn read_dated(
        &self,
        repository: &GithubRepository,
        kind: GithubReadKind,
        mut stop: watch::Receiver<bool>,
    ) -> Result<GithubRead, GithubReadError> {
        let generation = self
            .inner
            .access
            .generation()
            .ok_or(GithubReadError::NotConnected)?;
        let mut read_guard = Some(tokio::select! {
            biased;
            _ = stop.wait_for(|stopped| *stopped) => return Err(GithubReadError::Cancelled),
            read = self.inner.read_in(generation) => {
                read.map_err(|_| GithubReadError::NotConnected)?
            }
        });
        // Cancellation can arrive as the gate opens. Inspect it before copying
        // the token, and let it win over a simultaneously ready adapter below.
        if *stop.borrow() || stop.has_changed().is_err() {
            return Err(GithubReadError::Cancelled);
        }
        let (serial, mut token) = self.inner.current_token(generation, None)?;
        let key = repository.path(kind).ok();
        for attempt in 0..2 {
            if read_guard.is_none() {
                read_guard = Some(tokio::select! {
                    biased;
                    _ = stop.wait_for(|stopped| *stopped) => return Err(GithubReadError::Cancelled),
                    read = self.inner.read_in(generation) => {
                        read.map_err(|_| GithubReadError::NotConnected)?
                    }
                });
                if *stop.borrow() || stop.has_changed().is_err() {
                    return Err(GithubReadError::Cancelled);
                }
                let (_, current) = self.inner.current_token(generation, Some(serial))?;
                token = current;
            }
            let sent = self
                .inner
                .budget
                .begin(&token, key.as_deref(), self.inner.timer.now())
                .map_err(GithubReadError::Api)?;
            let etag = sent.as_ref().map(|sent| sent.etag().to_owned());
            let response = tokio::select! {
                biased;
                _ = stop.wait_for(|stopped| *stopped) => return Err(GithubReadError::Cancelled),
                response = self.inner.api.read_repository(&token, repository, kind, etag.as_deref()) => response,
            };
            if self.inner.access.generation() != Some(generation) {
                return Err(GithubReadError::NotConnected);
            }
            let landed = self
                .inner
                .budget
                .land(
                    &token,
                    key.as_deref(),
                    sent,
                    response,
                    self.inner.timer.now(),
                )
                .map_err(GithubReadError::Api);
            if attempt == 0
                && matches!(
                    landed,
                    Err(GithubReadError::Api(GithubReadFailure::Unauthorized))
                )
            {
                drop(read_guard.take());
                let refresh_rx =
                    self.inner
                        .spawn_refresh_after_unauthorized(generation, serial, token.clone());
                let refreshed = tokio::select! {
                    biased;
                    _ = stop.wait_for(|stopped| *stopped) => return Err(GithubReadError::Cancelled),
                    fresh = refresh_rx => fresh.ok().flatten(),
                };
                if *stop.borrow() || stop.has_changed().is_err() {
                    return Err(GithubReadError::Cancelled);
                }
                self.inner.current_token(generation, Some(serial))?;
                if let Some(fresh) = refreshed {
                    token = fresh;
                    continue;
                }
            }
            return landed;
        }
        Err(GithubReadError::Api(GithubReadFailure::Unauthorized))
    }

    /// Read the signed-in person's own installations within the vault
    /// generation that admitted this call, as `read_repository` does.
    pub async fn read_user(&self, read: GithubUserRead) -> Result<Value, GithubReadError> {
        let generation = self
            .inner
            .access
            .generation()
            .ok_or(GithubReadError::NotConnected)?;
        let mut read_guard = Some(
            self.inner
                .read_in(generation)
                .await
                .map_err(|_| GithubReadError::NotConnected)?,
        );
        let (serial, mut token) = self.inner.current_token(generation, None)?;
        for attempt in 0..2 {
            if read_guard.is_none() {
                read_guard = Some(
                    self.inner
                        .read_in(generation)
                        .await
                        .map_err(|_| GithubReadError::NotConnected)?,
                );
                let (_, current) = self.inner.current_token(generation, Some(serial))?;
                token = current;
            }
            self.inner
                .budget
                .begin(&token, None, self.inner.timer.now())
                .map_err(GithubReadError::Api)?;
            let response = self.inner.api.read_user(&token, read).await;
            if self.inner.access.generation() != Some(generation) {
                return Err(GithubReadError::NotConnected);
            }
            let landed = self
                .inner
                .budget
                .land(&token, None, None, response, self.inner.timer.now())
                .map(|read| read.value)
                .map_err(GithubReadError::Api);
            if attempt == 0
                && matches!(
                    landed,
                    Err(GithubReadError::Api(GithubReadFailure::Unauthorized))
                )
            {
                drop(read_guard.take());
                let refreshed = self
                    .inner
                    .spawn_refresh_after_unauthorized(generation, serial, token.clone())
                    .await
                    .ok()
                    .flatten();
                self.inner.current_token(generation, Some(serial))?;
                if let Some(fresh) = refreshed {
                    token = fresh;
                    continue;
                }
            }
            return landed;
        }
        Err(GithubReadError::Api(GithubReadFailure::Unauthorized))
    }

    pub async fn write_repository(
        &self,
        repository: &GithubRepository,
        kind: GithubWriteKind,
        payload: Value,
    ) -> Result<GithubWriteOutcome, GithubReadError> {
        let generation = self
            .inner
            .access
            .generation()
            .ok_or(GithubReadError::NotConnected)?;
        let mut read_guard = Some(
            self.inner
                .read_in(generation)
                .await
                .map_err(|_| GithubReadError::NotConnected)?,
        );
        let (serial, mut token) = self.inner.current_token(generation, None)?;
        for attempt in 0..2 {
            if read_guard.is_none() {
                read_guard = Some(
                    self.inner
                        .read_in(generation)
                        .await
                        .map_err(|_| GithubReadError::NotConnected)?,
                );
                let (_, current) = self.inner.current_token(generation, Some(serial))?;
                token = current;
            }
            self.inner
                .budget
                .begin(&token, None, self.inner.timer.now())
                .map_err(GithubReadError::Api)?;
            let response = self
                .inner
                .api
                .write_repository(&token, repository, kind, payload.clone())
                .await;
            if self.inner.access.generation() != Some(generation) {
                return Err(GithubReadError::NotConnected);
            }
            let created = response.meta.created;
            let landed = self
                .inner
                .budget
                .land(&token, None, None, response, self.inner.timer.now())
                .map(|read| GithubWriteOutcome {
                    value: read.value,
                    created,
                })
                .map_err(GithubReadError::Api);
            if attempt == 0
                && matches!(
                    landed,
                    Err(GithubReadError::Api(GithubReadFailure::Unauthorized))
                )
            {
                drop(read_guard.take());
                let refreshed = self
                    .inner
                    .spawn_refresh_after_unauthorized(generation, serial, token.clone())
                    .await
                    .ok()
                    .flatten();
                self.inner.current_token(generation, Some(serial))?;
                if let Some(fresh) = refreshed {
                    token = fresh;
                    continue;
                }
            }
            return landed;
        }
        Err(GithubReadError::Api(GithubReadFailure::Unauthorized))
    }

    /// Restore encrypted persistence after an explicit vault unlock. No provider call.
    pub async fn restore(&self) -> Result<(), GithubError> {
        if self.inner.store.discard_plaintext().await.is_err() {
            tracing::error!("the plaintext GitHub sign-in could not be removed");
            return Err(GithubError::StoreUnavailable);
        }
        let generation = self
            .inner
            .access
            .generation()
            .ok_or(GithubError::StoreUnavailable)?;
        let _change = self.inner.change_in(generation).await?;
        self.inner
            .retire_stale()
            .map_err(|_| GithubError::AuditUnavailable)?;
        if self.inner.state.lock().unwrap().generation() == Some(generation) {
            return Ok(());
        }
        let saved = match self.inner.store.load(generation).await {
            Ok(saved) => saved,
            Err(_) => {
                self.inner.publish(
                    generation,
                    State::signed_out(Some(ConnectEnd::StoreUnavailable)),
                );
                return Err(GithubError::StoreUnavailable);
            }
        };
        let serial = self.inner.next_sign_in();
        self.inner
            .in_generation(generation, |state| {
                if state.generation() == Some(generation) {
                    return;
                }
                *state = match saved {
                    Some(sign_in) => State::Connected {
                        generation,
                        serial,
                        sign_in,
                        unrecorded: false,
                    },
                    None => State::signed_out(None),
                };
            })
            .ok_or(GithubError::StoreUnavailable)?;
        Ok(())
    }
    /// Vault closure removes cached token/code ownership without deleting persistence.
    pub fn clear_locked(&self) -> Result<(), AuditUnavailable> {
        self.inner.retire_stale()
    }

    /// Start a sign-in, or answer the one already waiting or held: asking
    /// again is safe.
    pub async fn connect(&self, caller: GithubCaller) -> Result<GithubStatus, GithubError> {
        let inner = &self.inner;
        let generation = inner
            .access
            .generation()
            .ok_or(GithubError::StoreUnavailable)?;
        let _change = inner.change_in(generation).await?;
        inner
            .retire_stale()
            .map_err(|_| GithubError::AuditUnavailable)?;
        if !matches!(&*inner.state.lock().unwrap(), State::SignedOut { .. }) {
            return Ok(inner.status());
        }
        let operation_id = Uuid::new_v4().to_string();
        let record = |event| GithubAuditRecord {
            operation_id: operation_id.clone(),
            caller: caller.clone(),
            event,
        };
        inner
            .audit
            .record(&record(GithubAuditEvent::ConnectRequested))
            .await
            .map_err(|_| GithubError::AuditUnavailable)?;
        let authorization = match inner.api.request_device_code().await {
            Ok(authorization) => authorization,
            Err(failure) => {
                let (end, cause, error) = match failure {
                    ApiFailure::Rejected | ApiFailure::Unauthorized => (
                        ConnectEnd::Rejected,
                        EndCause::GithubAnswered,
                        GithubError::Rejected,
                    ),
                    ApiFailure::Unreachable | ApiFailure::Malformed | ApiFailure::TooLarge => (
                        ConnectEnd::Unreachable,
                        EndCause::GithubUnreachable,
                        GithubError::Unreachable,
                    ),
                };
                // Nothing started, whether or not the end is on record: the
                // answer says why it did not, and the status that it is not
                // on record.
                let unrecorded = inner
                    .audit
                    .record(&record(GithubAuditEvent::ConnectEnded { end, cause }))
                    .await
                    .is_err();
                if unrecorded {
                    tracing::error!(?end, "the end of a GitHub sign-in could not be recorded");
                }
                inner.publish(
                    generation,
                    State::SignedOut {
                        last: Some(end),
                        unrecorded,
                    },
                );
                return Err(error);
            }
        };
        let published = inner
            .in_generation(generation, |state| {
                let expires_at = inner.timer.now() + authorization.expires_in;
                let poll = inner.tasks.spawn(Box::pin(poll(
                    Arc::downgrade(inner),
                    operation_id.clone(),
                    authorization.device_code,
                    authorization.interval,
                    expires_at,
                )));
                *state = State::Connecting(Attempt {
                    generation,
                    operation_id: operation_id.clone(),
                    caller: caller.clone(),
                    user_code: authorization.user_code,
                    verification_uri: authorization.verification_uri,
                    expires_at,
                    poll,
                });
            })
            .is_some();
        if !published {
            inner
                .audit
                .record(&record(GithubAuditEvent::ConnectEnded {
                    end: ConnectEnd::StoreUnavailable,
                    cause: EndCause::VaultLocked,
                }))
                .await
                .map_err(|_| GithubError::AuditUnavailable)?;
            return Err(GithubError::StoreUnavailable);
        }

        Ok(inner.status())
    }

    /// Stop the sign-in waiting, if one is. A sign-in already held is left
    /// as it is: that is [`Self::disconnect`]'s.
    pub async fn cancel(&self, caller: GithubCaller) -> Result<GithubStatus, GithubError> {
        let generation = self
            .inner
            .access
            .generation()
            .ok_or(GithubError::StoreUnavailable)?;
        let _change = self.inner.change_in(generation).await?;
        self.inner
            .retire_stale()
            .map_err(|_| GithubError::AuditUnavailable)?;
        self.inner.cancel_held(caller).await
    }

    /// Forget the sign-in held, or stop the one waiting. GitHub keeps the
    /// authorization until the person revokes it there; this gateway no
    /// longer holds or gives out its token.
    pub async fn disconnect(&self, caller: GithubCaller) -> Result<GithubStatus, GithubError> {
        let inner = &self.inner;
        let generation = inner
            .access
            .generation()
            .ok_or(GithubError::StoreUnavailable)?;
        let _change = inner.change_in(generation).await?;
        inner
            .retire_stale()
            .map_err(|_| GithubError::AuditUnavailable)?;
        // Read, then let go of the state before answering from it.
        let held = match &*inner.state.lock().unwrap() {
            State::Connected { sign_in, .. } => Held::SignedIn(sign_in.account.clone()),
            State::Connecting(_) | State::Saving { .. } => Held::Waiting,
            State::SignedOut { .. } => Held::Nothing,
        };
        let account = match held {
            Held::SignedIn(account) => account,
            Held::Waiting => return inner.cancel_held(caller).await,
            // Nothing is held, but a token whose save failed after it was
            // written may still be on disk: it goes too, or the next start
            // would hold it.
            Held::Nothing => {
                inner
                    .store
                    .delete(generation)
                    .await
                    .map_err(|_| GithubError::StoreUnavailable)?;
                return Ok(inner.status());
            }
        };
        let operation_id = Uuid::new_v4().to_string();
        let record = |event| GithubAuditRecord {
            operation_id: operation_id.clone(),
            caller: caller.clone(),
            event,
        };
        inner
            .audit
            .record(&record(GithubAuditEvent::DisconnectRequested { account }))
            .await
            .map_err(|_| GithubError::AuditUnavailable)?;
        if inner.store.delete(generation).await.is_err() {
            // Still signed in, and refused for that; a failure the audit
            // will not keep either is said by the status too.
            if inner
                .audit
                .record(&record(GithubAuditEvent::DisconnectFailed))
                .await
                .is_err()
            {
                tracing::error!("a failed GitHub sign-out could not be recorded");
                inner.in_generation(generation, |state| {
                    if let State::Connected { unrecorded, .. } = state {
                        *unrecorded = true;
                    }
                });
            }
            return Err(GithubError::StoreUnavailable);
        }
        inner.publish(generation, State::signed_out(None));
        if inner
            .audit
            .record(&record(GithubAuditEvent::Disconnected))
            .await
            .is_err()
        {
            // Signed out all the same: the token is gone.
            inner.publish(
                generation,
                State::SignedOut {
                    last: None,
                    unrecorded: true,
                },
            );
            return Err(GithubError::AuditUnavailable);
        }
        Ok(inner.status())
    }
}

/// What `disconnect` found held.
enum Held {
    SignedIn(nessa_github::domain::GithubAccount),
    Waiting,
    Nothing,
}

impl Inner {
    fn next_sign_in(&self) -> u64 {
        self.sign_ins.fetch_add(1, Ordering::Relaxed) + 1
    }

    fn gate_for(&self, generation: u64) -> Result<GenerationGate, GithubError> {
        let mut changes = self.changes.lock().unwrap();
        if self.access.generation() != Some(generation) {
            return Err(GithubError::StoreUnavailable);
        }
        if changes.as_ref().is_none_or(|(held, _)| *held != generation) {
            *changes = Some((
                generation,
                GenerationGate {
                    changes: Arc::new(tokio::sync::RwLock::new(())),
                    refresh: Arc::new(tokio::sync::Mutex::new(())),
                },
            ));
        }
        Ok(changes.as_ref().expect("assigned above").1.clone())
    }

    fn current_token(
        &self,
        generation: u64,
        expected_serial: Option<u64>,
    ) -> Result<(u64, AccessToken), GithubReadError> {
        match &*self.state.lock().unwrap() {
            State::Connected {
                generation: held,
                serial,
                sign_in,
                ..
            } if *held == generation
                && expected_serial.is_none_or(|expected| *serial == expected)
                && self.access.generation() == Some(generation) =>
            {
                Ok((*serial, sign_in.token.clone()))
            }
            _ => Err(GithubReadError::NotConnected),
        }
    }

    fn spawn_refresh_after_unauthorized(
        self: &Arc<Self>,
        generation: u64,
        serial: u64,
        failed_token: AccessToken,
    ) -> tokio::sync::oneshot::Receiver<Option<AccessToken>> {
        let (tx, rx) = tokio::sync::oneshot::channel();
        let inner = self.clone();
        self.tasks.spawn(Box::pin(async move {
            let outcome = inner
                .refresh_after_unauthorized(generation, serial, &failed_token)
                .await;
            let _ = tx.send(outcome);
        }));
        rx
    }

    async fn refresh_after_unauthorized(
        &self,
        generation: u64,
        serial: u64,
        failed_token: &AccessToken,
    ) -> Option<AccessToken> {
        let gate = self.gate_for(generation).ok()?;
        let _guard = gate.refresh.lock().await;
        let (account, refresh_token) = {
            let state = self.state.lock().unwrap();
            match &*state {
                State::Connected {
                    generation: held,
                    serial: current_serial,
                    sign_in,
                    ..
                } if *held == generation
                    && *current_serial == serial
                    && self.access.generation() == Some(generation) =>
                {
                    if sign_in.token != *failed_token {
                        return Some(sign_in.token.clone());
                    }
                    let refresh = sign_in.refresh_token.clone()?;
                    (sign_in.account.clone(), refresh)
                }
                _ => return None,
            }
        };
        let refreshed = match self.api.refresh_token(&refresh_token).await {
            Ok(tokens) => tokens,
            Err(error) => {
                tracing::warn!(?error, "GitHub access token refresh failed");
                return None;
            }
        };
        let updated = nessa_github::application::refreshed(
            &GithubSignIn {
                account,
                token: failed_token.clone(),
                refresh_token: Some(refresh_token),
            },
            refreshed,
        );
        let Ok(_read) = self.read_in(generation).await else {
            return None;
        };
        if self.current_token(generation, Some(serial)).is_err() {
            return None;
        }
        if self.store.save(generation, &updated).await.is_err() {
            tracing::warn!("refreshed GitHub access token could not be persisted");
            return None;
        }
        let mut state = self.state.lock().unwrap();
        match &mut *state {
            State::Connected {
                generation: held,
                serial: current_serial,
                sign_in,
                ..
            } if *held == generation
                && *current_serial == serial
                && self.access.generation() == Some(generation) =>
            {
                let token = updated.token.clone();
                *sign_in = updated;
                tracing::info!("refreshed GitHub access token");
                Some(token)
            }
            _ => None,
        }
    }

    async fn read_in(
        &self,
        generation: u64,
    ) -> Result<tokio::sync::OwnedRwLockReadGuard<()>, GithubError> {
        let gate = self.gate_for(generation)?;
        let guard = gate.changes.read_owned().await;
        if self.access.generation() != Some(generation) {
            return Err(GithubError::StoreUnavailable);
        }
        Ok(guard)
    }

    /// Same-session IO and publication have one ordering owner. Replacing the
    /// gate for a new vault generation never makes its unlock wait on old IO.
    async fn change_in(
        &self,
        generation: u64,
    ) -> Result<tokio::sync::OwnedRwLockWriteGuard<()>, GithubError> {
        let gate = self.gate_for(generation)?;
        let guard = gate.changes.write_owned().await;
        if self.access.generation() != Some(generation) {
            return Err(GithubError::StoreUnavailable);
        }
        Ok(guard)
    }
    fn in_generation<T>(&self, generation: u64, apply: impl FnOnce(&mut State) -> T) -> Option<T> {
        let mut state = self.state.lock().unwrap();
        if self.access.generation() != Some(generation) {
            return None;
        }
        Some(apply(&mut state))
    }
    fn publish(&self, generation: u64, next: State) {
        if self
            .in_generation(generation, |state| *state = next)
            .is_none()
        {
            tracing::debug!("discarded a stale GitHub cache publication");
        }
    }

    /// The held generation, not current availability, decides which cache is retired.
    fn retire_stale(&self) -> Result<(), AuditUnavailable> {
        let previous = {
            let mut state = self.state.lock().unwrap();
            if state.generation().is_none() || state.generation() == self.access.generation() {
                return Ok(());
            }
            std::mem::replace(&mut *state, State::signed_out(None))
        };
        if let State::Connecting(attempt) = previous {
            attempt.poll.abort();
            self.audit.record_cleanup(&GithubAuditRecord {
                operation_id: attempt.operation_id,
                caller: attempt.caller,
                event: GithubAuditEvent::ConnectEnded {
                    end: ConnectEnd::StoreUnavailable,
                    cause: EndCause::VaultLocked,
                },
            })?;
        }
        Ok(())
    }
    fn status(&self) -> GithubStatus {
        if self.retire_stale().is_err() {
            tracing::error!("GitHub vault cleanup audit failed");
        }
        let state = self.state.lock().unwrap();
        if state.generation().is_some() && state.generation() != self.access.generation() {
            return GithubStatus::SignedOut {
                last: None,
                unrecorded: false,
            };
        }
        match &*state {
            State::SignedOut { last, unrecorded } => GithubStatus::SignedOut {
                last: *last,
                unrecorded: *unrecorded,
            },
            State::Connecting(attempt) => self.connecting_status(
                &attempt.user_code,
                &attempt.verification_uri,
                attempt.expires_at,
            ),
            State::Saving {
                user_code,
                verification_uri,
                expires_at,
                ..
            } => self.connecting_status(user_code, verification_uri, *expires_at),
            State::Connected {
                sign_in,
                unrecorded,
                ..
            } => GithubStatus::Connected {
                account: sign_in.account.clone(),
                unrecorded: *unrecorded,
            },
        }
    }

    fn connecting_status(
        &self,
        user_code: &str,
        verification_uri: &str,
        expires_at: Moment,
    ) -> GithubStatus {
        GithubStatus::Connecting {
            user_code: user_code.to_owned(),
            verification_uri: verification_uri.to_owned(),
            expires_in_seconds: expires_at.since(self.timer.now()).as_secs(),
        }
    }

    /// Cancel the attempt waiting, with `changes` held.
    async fn cancel_held(&self, by: GithubCaller) -> Result<GithubStatus, GithubError> {
        let attempt = {
            let mut state = self.state.lock().unwrap();
            if !matches!(&*state, State::Connecting(_)) {
                drop(state);
                return Ok(self.status());
            }
            match std::mem::replace(&mut *state, State::signed_out(Some(ConnectEnd::Cancelled))) {
                State::Connecting(attempt) => attempt,
                _ => unreachable!("matched above"),
            }
        };
        let generation = attempt.generation;
        attempt.poll.abort();
        // The cancel stands whether or not its record can be kept: the
        // attempt is not left polling for a code nobody is shown. A missing
        // record is refused now and said by the status after.
        let recorded = self
            .audit
            .record(&GithubAuditRecord {
                operation_id: attempt.operation_id,
                caller: attempt.caller,
                event: GithubAuditEvent::ConnectCancelled { by },
            })
            .await;
        if recorded.is_err() {
            self.publish(
                generation,
                State::SignedOut {
                    last: Some(ConnectEnd::Cancelled),
                    unrecorded: true,
                },
            );
            return Err(GithubError::AuditUnavailable);
        }
        Ok(self.status())
    }

    /// The attempt `operation_id`'s caller, while it is the one waiting.
    fn waiting(&self, operation_id: &str) -> Option<(GithubCaller, u64)> {
        if self.retire_stale().is_err() {
            tracing::error!("GitHub vault cleanup audit failed");
        }
        match &*self.state.lock().unwrap() {
            State::Connecting(attempt) if attempt.operation_id == operation_id => {
                Some((attempt.caller.clone(), attempt.generation))
            }
            _ => None,
        }
    }

    fn take_waiting(
        &self,
        operation_id: &str,
        projection: impl FnOnce(&Attempt) -> State,
    ) -> Option<Attempt> {
        if self.retire_stale().is_err() {
            tracing::error!("GitHub vault cleanup audit failed");
        }
        let mut state = self.state.lock().unwrap();
        if !matches!(&*state,State::Connecting(attempt) if attempt.operation_id==operation_id && self.access.generation()==Some(attempt.generation))
        {
            return None;
        }
        match std::mem::replace(&mut *state, State::signed_out(None)) {
            State::Connecting(attempt) => {
                // Taking terminal ownership and replacing the public projection
                // are one transition; a status read cannot observe the temporary value.
                *state = projection(&attempt);
                Some(attempt)
            }
            _ => unreachable!("matched above"),
        }
    }

    /// End the attempt `operation_id` without a sign-in, if it is still the
    /// one waiting.
    async fn end(&self, operation_id: &str, end: ConnectEnd, cause: EndCause) {
        let Some((_, generation)) = self.waiting(operation_id) else {
            return;
        };
        let Ok(_change) = self.change_in(generation).await else {
            return;
        };
        let Some(attempt) = self.take_waiting(operation_id, |_| State::signed_out(None)) else {
            return;
        };
        let generation = attempt.generation;
        let caller = attempt.caller;
        // The attempt ends either way; a missing record is said, not hidden.
        let unrecorded = self
            .audit
            .record(&GithubAuditRecord {
                operation_id: operation_id.to_owned(),
                caller,
                event: GithubAuditEvent::ConnectEnded { end, cause },
            })
            .await
            .is_err();
        if unrecorded {
            tracing::error!(?end, "the end of a GitHub sign-in could not be recorded");
        }
        self.publish(
            generation,
            State::SignedOut {
                last: Some(end),
                unrecorded,
            },
        );
    }

    /// Keep `sign_in` for the attempt `operation_id`, if it is still the one
    /// waiting: recorded first, then stored, then given to agents.
    async fn complete(&self, operation_id: &str, sign_in: GithubSignIn) {
        let Some((_, generation)) = self.waiting(operation_id) else {
            return;
        };
        let Ok(_change) = self.change_in(generation).await else {
            return;
        };
        let (generation, caller) = {
            let Some(attempt) = self.take_waiting(operation_id, |attempt| State::Saving {
                generation: attempt.generation,
                user_code: attempt.user_code.clone(),
                verification_uri: attempt.verification_uri.clone(),
                expires_at: attempt.expires_at,
            }) else {
                return;
            };
            (attempt.generation, attempt.caller)
        };
        let record = |event| GithubAuditRecord {
            operation_id: operation_id.to_owned(),
            caller: caller.clone(),
            event,
        };
        if self
            .audit
            .record(&record(GithubAuditEvent::Connected {
                account: sign_in.account.clone(),
            }))
            .await
            .is_err()
        {
            tracing::error!("a GitHub sign-in could not be recorded; its token is dropped");
            // The end itself says the record is what failed.
            self.publish(
                generation,
                State::signed_out(Some(ConnectEnd::AuditUnavailable)),
            );
            return;
        }
        if self.store.save(generation, &sign_in).await.is_err() {
            // A save can fail after the file was already written (its
            // directory not synced): delete it, so a dropped token is never
            // held again at the next start. A file that cannot be deleted
            // either is said in the log; disconnecting deletes it later.
            if self.store.delete(generation).await.is_err() {
                tracing::error!("a GitHub sign-in that could not be stored could not be deleted");
            }
            tracing::error!("a GitHub sign-in could not be stored; its token is dropped");
            let unrecorded = self
                .audit
                .record(&record(GithubAuditEvent::ConnectEnded {
                    end: ConnectEnd::StoreUnavailable,
                    cause: if self.access.generation() == Some(generation) {
                        EndCause::StoreFailed
                    } else {
                        EndCause::VaultLocked
                    },
                }))
                .await
                .is_err();
            if unrecorded {
                tracing::error!("the end of a GitHub sign-in could not be recorded");
            }
            self.publish(
                generation,
                State::SignedOut {
                    last: Some(ConnectEnd::StoreUnavailable),
                    unrecorded,
                },
            );
            return;
        }
        let serial = self.next_sign_in();
        self.publish(
            generation,
            State::Connected {
                generation,
                serial,
                sign_in,
                unrecorded: false,
            },
        );
    }
}

/// Poll GitHub for the attempt `operation_id` every `interval` until it is
/// approved, refused, or `expires_at` passes; then apply what was found. A
/// lost answer is asked again at the next interval. Holds the owner only
/// weakly, so a gateway that has let go of it is not kept polling.
async fn poll(
    owner: Weak<Inner>,
    operation_id: String,
    device_code: DeviceCode,
    mut interval: Duration,
    expires_at: Moment,
) {
    let mut granted: Option<(AccessToken, Option<AccessToken>)> = None;
    loop {
        let Some(inner) = owner.upgrade() else {
            return;
        };
        if inner.waiting(&operation_id).is_none() {
            return;
        }
        let timer = inner.timer.clone();
        let api = inner.api.clone();
        drop(inner);
        let next = timer.now() + interval;
        if next >= expires_at {
            timer.sleep_until(expires_at).await;
            // Approved, but whose it is never came back: not the code's fault.
            let end = if granted.is_some() {
                ConnectEnd::Unreachable
            } else {
                ConnectEnd::Expired
            };
            return finish(&owner, &operation_id, end, EndCause::DeadlinePassed).await;
        }
        timer.sleep_until(next).await;
        if owner
            .upgrade()
            .is_none_or(|inner| inner.waiting(&operation_id).is_none())
        {
            return;
        }
        let (token, refresh_token) = match &granted {
            Some((token, refresh)) => (token.clone(), refresh.clone()),
            None => match within(timer.as_ref(), expires_at, api.poll(&device_code)).await {
                Err(_) => {
                    return finish(
                        &owner,
                        &operation_id,
                        ConnectEnd::Expired,
                        EndCause::DeadlinePassed,
                    )
                    .await
                }
                Ok(answer) => match poll_step(answer, interval) {
                    PollStep::Wait(next) => {
                        interval = next;
                        continue;
                    }
                    PollStep::End(end) => {
                        return finish(&owner, &operation_id, end, EndCause::GithubAnswered).await
                    }
                    PollStep::Granted {
                        token,
                        refresh_token,
                    } => {
                        granted = Some((token.clone(), refresh_token.clone()));
                        (token, refresh_token)
                    }
                },
            },
        };
        if owner
            .upgrade()
            .is_none_or(|inner| inner.waiting(&operation_id).is_none())
        {
            return;
        }
        // Approved: whose it is. A lost answer is asked again until the code
        // would have expired; a refused token is not GitHub's to give.
        match within(timer.as_ref(), expires_at, api.account(&token)).await {
            Ok(answer) => match account_step(answer) {
                AccountStep::Signed(account) => {
                    if let Some(inner) = owner.upgrade() {
                        inner
                            .complete(
                                &operation_id,
                                GithubSignIn {
                                    account,
                                    token,
                                    refresh_token,
                                },
                            )
                            .await;
                    }
                    return;
                }
                AccountStep::AskAgain => continue,
                AccountStep::End(end) => {
                    return finish(&owner, &operation_id, end, EndCause::GithubAnswered).await
                }
            },
            Err(_) => {
                return finish(
                    &owner,
                    &operation_id,
                    ConnectEnd::Unreachable,
                    EndCause::DeadlinePassed,
                )
                .await
            }
        }
    }
}

async fn finish(owner: &Weak<Inner>, operation_id: &str, end: ConnectEnd, cause: EndCause) {
    if let Some(inner) = owner.upgrade() {
        inner.end(operation_id, end, cause).await;
    }
}
