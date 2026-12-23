use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;

use base64::Engine as _;
use futures_util::future::join_all;
use nessa_auth::application::ports::Clock;
use nessa_cloud_sealing::{open_sign_in, public_half, to_text, SealingSecret, SignInLock};
use nessa_telemetry::{Failure, Run, RunId};
use zeroize::Zeroizing;

use super::ports::{
    CloudAccess, CloudAudit, CloudAuditEvent, CloudAuditRecord, CloudCallbackListener,
    CloudCallbackPage, CloudCallbackQuery, CloudCaller, CloudConnectionStore,
    CloudConnectionWatcher, CloudDeparture, CloudEndCause, CloudEndpoint, CloudTokenVerifier,
    PendingCloudCallback, StoreError,
};
use crate::nessa_cloud::domain::{
    AccountAccess, CloudAccount, ConnectEnd, SignInProvider, VerifiedCloudConnection,
};
use crate::nessa_cloud::publish::SystemRandomness;

pub const SIGN_IN_DEADLINE: Duration = Duration::from_secs(10 * 60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloudError {
    VaultLocked,
    StorageUnavailable,
    AuditUnavailable,
    CallbackUnavailable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CloudSignInView {
    Waiting {
        by: String,
        url: String,
        provider: Option<SignInProvider>,
    },
    Failed {
        cause: ConnectEnd,
        run: Option<RunId>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CloudStatusView {
    Locked,
    Disconnected {
        sign_in: Option<CloudSignInView>,
    },
    Connected {
        account: CloudAccount,
        sign_in: Option<CloudSignInView>,
    },
}

struct RunningAttempt {
    id: u64,
    operation_id: String,
    caller: CloudCaller,
    generation: u64,
    url: String,
    provider: Option<SignInProvider>,
    task: Option<tokio::task::AbortHandle>,
}

enum AttemptSlot {
    Idle,
    Waiting(RunningAttempt),
    Failed {
        generation: u64,
        cause: ConnectEnd,
        run: Option<RunId>,
    },
}

struct AttemptTracker {
    next_id: u64,
    slot: AttemptSlot,
}

pub struct NessaCloudConnections {
    access: Arc<dyn CloudAccess>,
    store: Arc<dyn CloudConnectionStore>,
    endpoint: Arc<dyn CloudEndpoint>,
    verifier: Arc<dyn CloudTokenVerifier>,
    callbacks: Arc<dyn CloudCallbackListener>,
    audit: Arc<dyn CloudAudit>,
    clock: Arc<dyn Clock>,
    deadline: Duration,
    changes: Arc<tokio::sync::Mutex<()>>,
    tracker: Arc<StdMutex<AttemptTracker>>,
    watchers: Arc<StdMutex<Vec<std::sync::Weak<dyn CloudConnectionWatcher>>>>,
    departures: StdMutex<Vec<std::sync::Weak<dyn CloudDeparture>>>,
}

impl NessaCloudConnections {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        access: Arc<dyn CloudAccess>,
        store: Arc<dyn CloudConnectionStore>,
        endpoint: Arc<dyn CloudEndpoint>,
        verifier: Arc<dyn CloudTokenVerifier>,
        callbacks: Arc<dyn CloudCallbackListener>,
        audit: Arc<dyn CloudAudit>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            access,
            store,
            endpoint,
            verifier,
            callbacks,
            audit,
            clock,
            deadline: SIGN_IN_DEADLINE,
            changes: Arc::new(tokio::sync::Mutex::new(())),
            tracker: Arc::new(StdMutex::new(AttemptTracker {
                next_id: 0,
                slot: AttemptSlot::Idle,
            })),
            watchers: Arc::new(StdMutex::new(Vec::new())),
            departures: StdMutex::new(Vec::new()),
        }
    }

    pub fn add_departure(&self, departure: std::sync::Weak<dyn CloudDeparture>) {
        let mut guard = self
            .departures
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.retain(|existing| existing.strong_count() > 0);
        guard.push(departure);
    }

    pub fn add_watcher(&self, watcher: std::sync::Weak<dyn CloudConnectionWatcher>) {
        let mut guard = self
            .watchers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.retain(|existing| existing.strong_count() > 0);
        guard.push(watcher);
    }

    pub fn with_deadline(mut self, deadline: Duration) -> Self {
        self.deadline = deadline;
        self
    }

    pub async fn status(&self) -> Result<CloudStatusView, CloudError> {
        let admitted_generation = self.access.generation();
        let _guard = self.changes.lock().await;
        self.retire_stale_attempt(self.access.generation()).await;
        let current_generation = self.access.generation();
        let Some(admitted) = admitted_generation else {
            return Ok(CloudStatusView::Locked);
        };
        if current_generation != Some(admitted) {
            return Ok(CloudStatusView::Locked);
        }
        self.read_status_for(admitted).await
    }

    pub async fn current_connection(
        &self,
    ) -> Result<Option<(u64, VerifiedCloudConnection)>, CloudError> {
        let admitted_generation = self.access.generation().ok_or(CloudError::VaultLocked)?;
        let _guard = self.changes.lock().await;
        self.retire_stale_attempt(self.access.generation()).await;
        if self.access.generation() != Some(admitted_generation) {
            return Err(CloudError::VaultLocked);
        }
        let loaded = self
            .store
            .load(admitted_generation)
            .await
            .map_err(map_store_error)?;
        Ok(loaded.map(|connection| (admitted_generation, connection)))
    }

    pub async fn account_access(&self) -> Result<Option<(u64, AccountAccess)>, CloudError> {
        Ok(self
            .current_connection()
            .await?
            .and_then(|(generation, connection)| Some((generation, connection.account_access()?))))
    }

    pub async fn start_sign_in(
        &self,
        caller: CloudCaller,
        provider: Option<SignInProvider>,
    ) -> Result<CloudStatusView, CloudError> {
        let generation = self.access.generation().ok_or(CloudError::VaultLocked)?;
        let _guard = self.changes.lock().await;
        self.retire_stale_attempt(self.access.generation()).await;
        if self.access.generation() != Some(generation) {
            return Err(CloudError::VaultLocked);
        }

        let operation_id = random_url_safe(16).map_err(|()| CloudError::CallbackUnavailable)?;
        let state_nonce = random_url_safe(24).map_err(|()| CloudError::CallbackUnavailable)?;
        let sealing_secret = SealingSecret::random(&SystemRandomness)
            .map_err(|_| CloudError::CallbackUnavailable)?;
        let sealing = public_half(&sealing_secret).map_err(|_| CloudError::CallbackUnavailable)?;

        if let Some((prev_operation_id, prev_caller)) = take_waiting_for(&self.tracker, generation)
        {
            self.audit
                .record(&CloudAuditRecord {
                    operation_id: prev_operation_id,
                    caller: prev_caller,
                    event: CloudAuditEvent::ConnectCancelled { by: caller.clone() },
                })
                .await
                .map_err(|_| CloudError::AuditUnavailable)?;
            if self.access.generation() != Some(generation) {
                return Err(CloudError::VaultLocked);
            }
        }

        self.audit
            .record(&CloudAuditRecord {
                operation_id: operation_id.clone(),
                caller: caller.clone(),
                event: CloudAuditEvent::ConnectRequested { provider },
            })
            .await
            .map_err(|_| CloudError::AuditUnavailable)?;

        if self.access.generation() != Some(generation) {
            let _ = self
                .audit
                .record(&CloudAuditRecord {
                    operation_id,
                    caller,
                    event: CloudAuditEvent::ConnectEnded {
                        end: ConnectEnd::VaultLocked,
                        cause: CloudEndCause::VaultLocked,
                    },
                })
                .await;
            return Err(CloudError::VaultLocked);
        }

        let mut pending = match self.callbacks.open().await {
            Ok(listener) => listener,
            Err(_) => {
                let _ = self
                    .audit
                    .record(&CloudAuditRecord {
                        operation_id,
                        caller,
                        event: CloudAuditEvent::ConnectEnded {
                            end: ConnectEnd::Rejected,
                            cause: CloudEndCause::CallbackOpenFailed,
                        },
                    })
                    .await;
                return Err(CloudError::CallbackUnavailable);
            }
        };

        if self.access.generation() != Some(generation) {
            drop(pending);
            let _ = self
                .audit
                .record(&CloudAuditRecord {
                    operation_id,
                    caller,
                    event: CloudAuditEvent::ConnectEnded {
                        end: ConnectEnd::VaultLocked,
                        cause: CloudEndCause::VaultLocked,
                    },
                })
                .await;
            return Err(CloudError::VaultLocked);
        }

        let redirect_uri = pending.redirect_uri();
        let enroll_url =
            self.endpoint
                .enroll_url(&redirect_uri, &state_nonce, &to_text(&sealing), provider);
        let attempt_id = {
            let mut tracker = lock_tracker(&self.tracker);
            tracker.next_id += 1;
            tracker.next_id
        };

        let changes = self.changes.clone();
        let tracker = self.tracker.clone();
        let access = self.access.clone();
        let store = self.store.clone();
        let endpoint = self.endpoint.clone();
        let verifier = self.verifier.clone();
        let audit = self.audit.clone();
        let clock = self.clock.clone();
        let watchers = self.watchers.clone();
        let until = nessa_timer::clock::now() + self.deadline;
        let task_operation_id = operation_id.clone();
        let task_caller = caller.clone();

        let spawned = tokio::spawn(Run::here().carry(async move {
            run_wait_loop(
                WaitContext {
                    attempt_id,
                    operation_id: task_operation_id,
                    caller: task_caller,
                    admitted_generation: generation,
                    provider,
                    state_nonce,
                    sealing_secret,
                    until,
                    changes,
                    tracker,
                    access,
                    store,
                    endpoint,
                    verifier,
                    audit,
                    clock,
                    watchers,
                },
                &mut *pending,
            )
            .await;
        }));

        {
            let mut tracker = lock_tracker(&self.tracker);
            tracker.slot = AttemptSlot::Waiting(RunningAttempt {
                id: attempt_id,
                operation_id,
                caller,
                generation,
                url: enroll_url,
                provider,
                task: Some(spawned.abort_handle()),
            });
        }

        self.read_status_for(generation).await
    }

    pub async fn cancel_sign_in(&self, caller: CloudCaller) -> Result<CloudStatusView, CloudError> {
        let admitted_generation = self.access.generation().ok_or(CloudError::VaultLocked)?;
        let _guard = self.changes.lock().await;
        self.retire_stale_attempt(self.access.generation()).await;
        if self.access.generation() != Some(admitted_generation) {
            return Err(CloudError::VaultLocked);
        }

        if let Some((operation_id, started_by)) =
            take_waiting_for(&self.tracker, admitted_generation)
        {
            self.audit
                .record(&CloudAuditRecord {
                    operation_id,
                    caller: started_by,
                    event: CloudAuditEvent::ConnectCancelled { by: caller },
                })
                .await
                .map_err(|_| CloudError::AuditUnavailable)?;
            if self.access.generation() != Some(admitted_generation) {
                return Err(CloudError::VaultLocked);
            }
        }

        self.read_status_for(admitted_generation).await
    }

    pub async fn disconnect(&self, caller: CloudCaller) -> Result<CloudStatusView, CloudError> {
        let generation = self.access.generation().ok_or(CloudError::VaultLocked)?;
        let _guard = self.changes.lock().await;
        self.retire_stale_attempt(self.access.generation()).await;
        if self.access.generation() != Some(generation) {
            return Err(CloudError::VaultLocked);
        }

        if let Some((prev_operation_id, prev_caller)) = take_waiting_for(&self.tracker, generation)
        {
            self.audit
                .record(&CloudAuditRecord {
                    operation_id: prev_operation_id,
                    caller: prev_caller,
                    event: CloudAuditEvent::ConnectCancelled { by: caller.clone() },
                })
                .await
                .map_err(|_| CloudError::AuditUnavailable)?;
            if self.access.generation() != Some(generation) {
                return Err(CloudError::VaultLocked);
            }
        } else {
            clear_failed_for(&self.tracker, generation);
        }

        let existing = self.store.load(generation).await.map_err(map_store_error)?;

        let Some(connection) = existing else {
            return self.read_status_for(generation).await;
        };

        let operation_id = random_url_safe(16).map_err(|()| CloudError::StorageUnavailable)?;
        self.audit
            .record(&CloudAuditRecord {
                operation_id: operation_id.clone(),
                caller: caller.clone(),
                event: CloudAuditEvent::DisconnectRequested {
                    account: connection.account().clone(),
                },
            })
            .await
            .map_err(|_| CloudError::AuditUnavailable)?;

        let told = TellsWatchers(&self.watchers);
        let departures: Vec<_> = self
            .departures
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .filter_map(std::sync::Weak::upgrade)
            .collect();
        join_all(
            departures
                .iter()
                .map(|departure| departure.departing(generation, &connection, &caller)),
        )
        .await;

        if self.access.generation() != Some(generation) {
            let _ = self
                .audit
                .record(&CloudAuditRecord {
                    operation_id,
                    caller,
                    event: CloudAuditEvent::DisconnectFailed,
                })
                .await;
            return Err(CloudError::VaultLocked);
        }

        let deleted = self.store.delete(generation).await;
        drop(told);
        if let Err(store_error) = deleted {
            let _ = self
                .audit
                .record(&CloudAuditRecord {
                    operation_id,
                    caller,
                    event: CloudAuditEvent::DisconnectFailed,
                })
                .await;
            return Err(map_store_error(store_error));
        }

        self.audit
            .record(&CloudAuditRecord {
                operation_id,
                caller,
                event: CloudAuditEvent::Disconnected,
            })
            .await
            .map_err(|_| CloudError::AuditUnavailable)?;

        self.read_status_for(generation).await
    }

    async fn retire_stale_attempt(&self, current_generation: Option<u64>) {
        let stale = {
            let mut tracker = lock_tracker(&self.tracker);
            match &tracker.slot {
                AttemptSlot::Waiting(running) if Some(running.generation) != current_generation => {
                    let AttemptSlot::Waiting(mut retired) =
                        std::mem::replace(&mut tracker.slot, AttemptSlot::Idle)
                    else {
                        unreachable!()
                    };
                    if let Some(task) = retired.task.take() {
                        task.abort();
                    }
                    Some((retired.operation_id, retired.caller))
                }
                AttemptSlot::Failed { generation, .. }
                    if Some(*generation) != current_generation =>
                {
                    tracker.slot = AttemptSlot::Idle;
                    None
                }
                _ => None,
            }
        };

        if let Some((operation_id, caller)) = stale {
            let _ = self
                .audit
                .record(&CloudAuditRecord {
                    operation_id,
                    caller,
                    event: CloudAuditEvent::ConnectEnded {
                        end: ConnectEnd::VaultLocked,
                        cause: CloudEndCause::VaultLocked,
                    },
                })
                .await;
        }
    }

    async fn read_status_for(&self, generation: u64) -> Result<CloudStatusView, CloudError> {
        let stored = match self.store.load(generation).await {
            Ok(stored) => stored,
            Err(StoreError::Locked) => {
                self.retire_stale_attempt(None).await;
                return Ok(CloudStatusView::Locked);
            }
            Err(StoreError::Unavailable) => return Err(CloudError::StorageUnavailable),
        };

        let sign_in = {
            let tracker = lock_tracker(&self.tracker);
            match &tracker.slot {
                AttemptSlot::Waiting(running) if running.generation == generation => {
                    Some(CloudSignInView::Waiting {
                        by: running.caller.principal_id.clone(),
                        url: running.url.clone(),
                        provider: running.provider,
                    })
                }
                AttemptSlot::Failed {
                    generation: failed_gen,
                    cause,
                    run,
                } if *failed_gen == generation => Some(CloudSignInView::Failed {
                    cause: *cause,
                    run: *run,
                }),
                _ => None,
            }
        };

        Ok(match stored {
            Some(connection) => CloudStatusView::Connected {
                account: connection.account().clone(),
                sign_in,
            },
            None => CloudStatusView::Disconnected { sign_in },
        })
    }
}

fn map_store_error(error: StoreError) -> CloudError {
    match error {
        StoreError::Locked => CloudError::VaultLocked,
        StoreError::Unavailable => CloudError::StorageUnavailable,
    }
}

fn take_waiting_for(
    tracker: &StdMutex<AttemptTracker>,
    generation: u64,
) -> Option<(String, CloudCaller)> {
    let mut guard = lock_tracker(tracker);
    match &guard.slot {
        AttemptSlot::Waiting(running) if running.generation == generation => {
            let AttemptSlot::Waiting(mut running) =
                std::mem::replace(&mut guard.slot, AttemptSlot::Idle)
            else {
                unreachable!()
            };
            if let Some(task) = running.task.take() {
                task.abort();
            }
            Some((running.operation_id, running.caller))
        }
        _ => None,
    }
}

fn clear_failed_for(tracker: &StdMutex<AttemptTracker>, generation: u64) {
    let mut guard = lock_tracker(tracker);
    if matches!(&guard.slot, AttemptSlot::Failed { generation: failed, .. } if *failed == generation)
    {
        guard.slot = AttemptSlot::Idle;
    }
}

struct WaitContext {
    attempt_id: u64,
    operation_id: String,
    caller: CloudCaller,
    admitted_generation: u64,
    provider: Option<SignInProvider>,
    state_nonce: String,
    sealing_secret: SealingSecret,
    until: nessa_timer::clock::Instant,
    changes: Arc<tokio::sync::Mutex<()>>,
    tracker: Arc<StdMutex<AttemptTracker>>,
    access: Arc<dyn CloudAccess>,
    store: Arc<dyn CloudConnectionStore>,
    endpoint: Arc<dyn CloudEndpoint>,
    verifier: Arc<dyn CloudTokenVerifier>,
    audit: Arc<dyn CloudAudit>,
    clock: Arc<dyn Clock>,
    watchers: Arc<StdMutex<Vec<std::sync::Weak<dyn CloudConnectionWatcher>>>>,
}

async fn run_wait_loop(ctx: WaitContext, pending: &mut dyn PendingCloudCallback) {
    loop {
        let arrived = nessa_timer::clock::timeout_at(ctx.until, pending.arrived()).await;
        let Ok(next) = arrived else {
            let _guard = ctx.changes.lock().await;
            if claim_running_attempt(&ctx.tracker, ctx.attempt_id) {
                set_failed(&ctx.tracker, ctx.admitted_generation, ConnectEnd::Expired);
                let _ = ctx
                    .audit
                    .record(&CloudAuditRecord {
                        operation_id: ctx.operation_id,
                        caller: ctx.caller,
                        event: CloudAuditEvent::ConnectEnded {
                            end: ConnectEnd::Expired,
                            cause: CloudEndCause::DeadlinePassed,
                        },
                    })
                    .await;
            }
            return;
        };

        let Some((query, reply)) = next else {
            let _guard = ctx.changes.lock().await;
            if claim_running_attempt(&ctx.tracker, ctx.attempt_id) {
                set_failed(&ctx.tracker, ctx.admitted_generation, ConnectEnd::Rejected);
                let _ = ctx
                    .audit
                    .record(&CloudAuditRecord {
                        operation_id: ctx.operation_id,
                        caller: ctx.caller,
                        event: CloudAuditEvent::ConnectEnded {
                            end: ConnectEnd::Rejected,
                            cause: CloudEndCause::CallbackOpenFailed,
                        },
                    })
                    .await;
            }
            return;
        };

        if query.state.as_deref() != Some(ctx.state_nonce.as_str()) {
            let _ = reply.send(CloudCallbackPage::Failed);
            continue;
        }

        let _guard = ctx.changes.lock().await;
        if !claim_running_attempt(&ctx.tracker, ctx.attempt_id) {
            let _ = reply.send(CloudCallbackPage::Failed);
            return;
        }

        let page = settle_callback(&ctx, query).await;
        let _ = reply.send(page);
        return;
    }
}

async fn settle_callback(ctx: &WaitContext, query: CloudCallbackQuery) -> CloudCallbackPage {
    if query.error.as_deref() == Some("access_denied") {
        set_failed(&ctx.tracker, ctx.admitted_generation, ConnectEnd::Denied);
        let _ = ctx
            .audit
            .record(&CloudAuditRecord {
                operation_id: ctx.operation_id.clone(),
                caller: ctx.caller.clone(),
                event: CloudAuditEvent::ConnectEnded {
                    end: ConnectEnd::Denied,
                    cause: CloudEndCause::BrowserAnswered,
                },
            })
            .await;
        return CloudCallbackPage::Failed;
    }

    if query.error.is_some() {
        return reject_attempt(ctx, ConnectEnd::Rejected, CloudEndCause::BrowserAnswered).await;
    }

    let Some(locked) = query.bundle.as_deref().filter(|text| !text.is_empty()) else {
        return reject_attempt(ctx, ConnectEnd::Rejected, CloudEndCause::BrowserAnswered).await;
    };

    let Some(verified) = opened_answer(ctx, locked) else {
        return reject_attempt(ctx, ConnectEnd::Rejected, CloudEndCause::BrowserAnswered).await;
    };

    if ctx.access.generation() != Some(ctx.admitted_generation) {
        return reject_attempt(ctx, ConnectEnd::VaultLocked, CloudEndCause::VaultLocked).await;
    }

    let prior = match ctx.store.load(ctx.admitted_generation).await {
        Ok(existing) => existing,
        Err(StoreError::Locked) => {
            return reject_attempt(ctx, ConnectEnd::VaultLocked, CloudEndCause::VaultLocked).await;
        }
        Err(StoreError::Unavailable) => {
            return reject_attempt(
                ctx,
                ConnectEnd::StoreUnavailable,
                CloudEndCause::StoreFailed,
            )
            .await;
        }
    };

    let saved = ctx.store.save(ctx.admitted_generation, &verified).await;
    notify_watchers(&ctx.watchers);
    match saved {
        Ok(()) => {}
        Err(StoreError::Locked) => {
            return reject_attempt(ctx, ConnectEnd::VaultLocked, CloudEndCause::VaultLocked).await;
        }
        Err(StoreError::Unavailable) => {
            return reject_attempt(
                ctx,
                ConnectEnd::StoreUnavailable,
                CloudEndCause::StoreFailed,
            )
            .await;
        }
    }

    if ctx
        .audit
        .record(&CloudAuditRecord {
            operation_id: ctx.operation_id.clone(),
            caller: ctx.caller.clone(),
            event: CloudAuditEvent::Connected {
                account: verified.account().clone(),
                provider: ctx.provider,
            },
        })
        .await
        .is_err()
    {
        match prior {
            Some(previous) => {
                let _ = ctx.store.save(ctx.admitted_generation, &previous).await;
            }
            None => {
                let _ = ctx.store.delete(ctx.admitted_generation).await;
            }
        }
        notify_watchers(&ctx.watchers);
        set_failed(
            &ctx.tracker,
            ctx.admitted_generation,
            ConnectEnd::AuditUnavailable,
        );
        return CloudCallbackPage::Failed;
    }

    lock_tracker(&ctx.tracker).slot = AttemptSlot::Idle;
    notify_watchers(&ctx.watchers);
    CloudCallbackPage::Connected
}

fn opened_answer(ctx: &WaitContext, locked: &str) -> Option<VerifiedCloudConnection> {
    let gateway = ctx.endpoint.gateway_public_key();
    let lock = SignInLock {
        device: &gateway.device_id(),
        state: &ctx.state_nonce,
    };
    let answer = open_sign_in(&ctx.sealing_secret, lock, locked).ok()?;
    let now_seconds = ctx.clock.unix_milliseconds() / 1000;
    ctx.verifier
        .verify_callback_bundle(&answer, gateway, now_seconds)
        .ok()
        .map(|connection| connection.with_signed_in_by(ctx.caller.principal_id.clone()))
}

async fn reject_attempt(
    ctx: &WaitContext,
    end: ConnectEnd,
    cause: CloudEndCause,
) -> CloudCallbackPage {
    set_failed(&ctx.tracker, ctx.admitted_generation, end);
    let _ = ctx
        .audit
        .record(&CloudAuditRecord {
            operation_id: ctx.operation_id.clone(),
            caller: ctx.caller.clone(),
            event: CloudAuditEvent::ConnectEnded { end, cause },
        })
        .await;
    CloudCallbackPage::Failed
}

fn claim_running_attempt(tracker: &StdMutex<AttemptTracker>, attempt_id: u64) -> bool {
    let mut guard = lock_tracker(tracker);
    match &mut guard.slot {
        AttemptSlot::Waiting(running) if running.id == attempt_id => {
            running.task = None;
            true
        }
        _ => false,
    }
}

fn set_failed(tracker: &StdMutex<AttemptTracker>, generation: u64, cause: ConnectEnd) {
    let run = cause.is_outage().then(|| told_outage(cause));
    lock_tracker(tracker).slot = AttemptSlot::Failed {
        generation,
        cause,
        run,
    };
}

fn told_outage(cause: ConnectEnd) -> RunId {
    let run = Run::here();
    if !run.has_failed() {
        run.raise_failed(
            Failure::of_request("nessaCloud.signIn", cause.as_str()),
            None,
        );
    }
    run.id()
}

fn random_url_safe(byte_len: usize) -> Result<String, ()> {
    let mut buffer = Zeroizing::new(vec![0u8; byte_len]);
    getrandom::fill(&mut buffer).map_err(|_| ())?;
    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(buffer.as_slice()))
}

fn lock_tracker(mutex: &StdMutex<AttemptTracker>) -> std::sync::MutexGuard<'_, AttemptTracker> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

struct TellsWatchers<'a>(&'a StdMutex<Vec<std::sync::Weak<dyn CloudConnectionWatcher>>>);

impl Drop for TellsWatchers<'_> {
    fn drop(&mut self) {
        notify_watchers(self.0);
    }
}

fn notify_watchers(watchers: &StdMutex<Vec<std::sync::Weak<dyn CloudConnectionWatcher>>>) {
    let upgraded: Vec<Arc<dyn CloudConnectionWatcher>> = {
        let mut guard = watchers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut live = Vec::with_capacity(guard.len());
        guard.retain(|weak| match weak.upgrade() {
            Some(strong) => {
                live.push(strong);
                true
            }
            None => false,
        });
        live
    };
    for watcher in upgraded {
        watcher.connection_changed();
    }
}
