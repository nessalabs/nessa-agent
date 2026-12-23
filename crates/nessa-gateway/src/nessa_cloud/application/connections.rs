use std::sync::{Arc, Mutex as StdMutex, Weak};
use std::time::Duration;

use base64::Engine as _;
use futures_util::future::join_all;
use nessa_account_key::domain::DeviceKeys;
use nessa_cloud_client::{
    CallProblem, CloudClient, DeviceCard, DeviceToken, FinishSignInError, PendingSignIn, SeedKey,
    SignInCode, Target,
};
use nessa_cloud_contract::{Account, DeviceKind};
use nessa_device_pairing::application::MachineName;
use nessa_telemetry::{Failure, Run, RunId};
use tokio::sync::Notify;
use url::Url;
use zeroize::Zeroizing;

use super::hands::Hands;
use super::ports::{
    CloudAccess, CloudAudit, CloudAuditEvent, CloudAuditRecord, CloudCallbackListener,
    CloudCallbackPage, CloudCallbackQuery, CloudCaller, CloudConnectionWatcher, CloudDeparture,
    CloudEndCause, CloudSignInStore, Departing, DeviceIdentities, DeviceIdentity,
    PendingCloudCallback, StoreError,
};
use super::records::SignInRecords;
use crate::nessa_cloud::domain::{listed_name, CloudAccount, CloudSignIn, ConnectEnd};

pub const SIGN_IN_DEADLINE: Duration = Duration::from_secs(10 * 60);
const NAMED_WITHIN: Duration = Duration::from_secs(5);
const ENDS_AGAIN_AFTER: Duration = Duration::from_secs(10 * 60);
const HEARS_AGAIN_AFTER: Duration = Duration::from_secs(30);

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

pub struct ConnectionParts {
    pub access: Arc<dyn CloudAccess>,
    pub store: Arc<dyn CloudSignInStore>,
    pub identities: Arc<dyn DeviceIdentities>,
    pub cloud: CloudClient,
    pub sign_in_page: Url,
    pub machine: Arc<dyn MachineName>,
    pub callbacks: Arc<dyn CloudCallbackListener>,
    pub audit: Arc<dyn CloudAudit>,
}

pub struct NessaCloudConnections {
    access: Arc<dyn CloudAccess>,
    records: SignInRecords,
    identities: Arc<dyn DeviceIdentities>,
    cloud: CloudClient,
    sign_in_page: Url,
    machine: Arc<dyn MachineName>,
    callbacks: Arc<dyn CloudCallbackListener>,
    audit: Arc<dyn CloudAudit>,
    deadline: Duration,
    changes: Arc<tokio::sync::Mutex<()>>,
    tracker: Arc<StdMutex<AttemptTracker>>,
    watchers: Arc<Watchers>,
    departures: StdMutex<Vec<Weak<dyn CloudDeparture>>>,
    one_code: Arc<tokio::sync::Mutex<()>>,
    hands: Hands,
    to_end: Arc<Notify>,
}

impl NessaCloudConnections {
    pub fn new(parts: ConnectionParts) -> Self {
        let to_end = Arc::<Notify>::default();
        Self {
            access: parts.access,
            records: SignInRecords::new(parts.store),
            identities: parts.identities,
            cloud: parts.cloud,
            sign_in_page: parts.sign_in_page,
            machine: parts.machine,
            callbacks: parts.callbacks,
            audit: parts.audit,
            deadline: SIGN_IN_DEADLINE,
            changes: Arc::new(tokio::sync::Mutex::new(())),
            tracker: Arc::new(StdMutex::new(AttemptTracker {
                next_id: 0,
                slot: AttemptSlot::Idle,
            })),
            watchers: Arc::new(StdMutex::new(Vec::new())),
            departures: StdMutex::new(Vec::new()),
            one_code: Arc::default(),
            hands: Hands::new(to_end.clone()),
            to_end,
        }
    }

    pub fn add_departure(&self, departure: Weak<dyn CloudDeparture>) {
        let mut guard = self
            .departures
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.retain(|existing| existing.strong_count() > 0);
        guard.push(departure);
    }

    pub fn add_watcher(&self, watcher: Weak<dyn CloudConnectionWatcher>) {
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

    pub(super) async fn current_sign_in(
        &self,
    ) -> Result<Option<(u64, CloudSignIn, DeviceKeys)>, CloudError> {
        let generation = self.access.generation().ok_or(CloudError::VaultLocked)?;
        let _guard = self.changes.lock().await;
        self.retire_stale_attempt(self.access.generation()).await;
        if self.access.generation() != Some(generation) {
            return Err(CloudError::VaultLocked);
        }
        let kept = self.records.read(generation).await;
        let Some(current) = kept.map_err(map_store_error)?.current().cloned() else {
            return Ok(None);
        };
        let own = self.identities.own(generation).await;
        let own = own.map_err(map_store_error)?;
        Ok((own.device == current.token.device()).then_some((generation, current, own.keys)))
    }

    pub(super) async fn keeps(
        &self,
        generation: u64,
        renewed: &DeviceToken,
    ) -> Result<(), CloudError> {
        let token = renewed.clone();
        let kept = self
            .records
            .change(generation, move |kept| kept.renews(token));
        let kept = kept.await.map_err(map_store_error)?;
        if kept.uses(renewed.sign_in()) {
            Ok(())
        } else {
            Err(CloudError::StorageUnavailable)
        }
    }

    pub(super) async fn is_refused(&self, generation: u64, sign_in: &str) {
        let mut is_recorded = false;
        while self.access.generation() == Some(generation) {
            let heard = self.hears(generation, sign_in, &mut is_recorded).await;
            let Err(problem) = heard else {
                return;
            };
            tracing::warn!(
                ?problem,
                "a sign-in Nessa Cloud ended is still to be dropped"
            );
            nessa_timer::clock::sleep(HEARS_AGAIN_AFTER).await;
        }
    }

    async fn hears(
        &self,
        generation: u64,
        sign_in: &str,
        is_recorded: &mut bool,
    ) -> Result<(), StoreError> {
        let _spent = self.one_code.lock().await;
        let _guard = self.changes.lock().await;
        let kept = self.records.read(generation).await?;
        let Some(current) = kept.current().filter(|_| kept.uses(sign_in)) else {
            return Ok(());
        };
        if !*is_recorded {
            *is_recorded = true;
            self.records_the_end_of(&current.account).await;
        }
        let told = TellsWatchers(&self.watchers);
        told.connection_ends().await;
        let ended = sign_in.to_owned();
        self.records
            .change(generation, move |kept| kept.is_refused(&ended))
            .await?;
        drop(told);
        if !is_waiting(&self.tracker) {
            set_failed(&self.tracker, generation, ConnectEnd::SignedOutByCloud);
        }
        Ok(())
    }

    async fn records_the_end_of(&self, account: &CloudAccount) {
        let account = account.clone();
        let recorded = match random_url_safe(16) {
            Ok(operation_id) => {
                let record = CloudAuditRecord {
                    operation_id,
                    caller: nessa_cloud_caller(),
                    event: CloudAuditEvent::SignedOutByCloud { account },
                };
                self.audit.record(&record).await.is_ok()
            }
            Err(()) => false,
        };
        if !recorded {
            tracing::error!("the end of a sign-in at Nessa Cloud could not be recorded");
        }
    }

    pub async fn run(connections: Weak<Self>) {
        while let Some(this) = connections.upgrade() {
            this.ends_what_is_left().await;
            let more = this.to_end.clone();
            drop(this);
            tokio::select! {
                () = more.notified() => {}
                () = nessa_timer::clock::sleep(ENDS_AGAIN_AFTER) => {}
            }
        }
    }

    pub async fn ends_what_is_left(&self) {
        let (generation, left, own) = {
            let _guard = self.changes.lock().await;
            let Some(generation) = self.access.generation() else {
                return;
            };
            let Ok(kept) = self.records.read(generation).await else {
                return;
            };
            let left = kept.to_end().iter();
            let left = left.filter(|token| !self.hands.have(token.sign_in()));
            let left: Vec<_> = left.cloned().collect();
            if left.is_empty() {
                return;
            }
            let Ok(own) = self.identities.own(generation).await else {
                return;
            };
            (generation, left, own)
        };
        for token in left {
            let sign_in = token.sign_in().to_owned();
            let ended = self.cloud.sign_out(token, key_of(&own));
            if let Err(problem) = ended.await {
                tracing::warn!(%problem, "a sign-in to Nessa Cloud is still to be ended");
                continue;
            }
            let forgets = self
                .records
                .change(generation, move |kept| kept.has_ended(&sign_in));
            if forgets.await.is_err() {
                return;
            }
        }
    }

    pub async fn start_sign_in(&self, caller: CloudCaller) -> Result<CloudStatusView, CloudError> {
        let generation = self.access.generation().ok_or(CloudError::VaultLocked)?;
        let _guard = self.changes.lock().await;
        self.retire_stale_attempt(self.access.generation()).await;
        if self.access.generation() != Some(generation) {
            return Err(CloudError::VaultLocked);
        }

        let operation_id = random_url_safe(16).map_err(|()| CloudError::CallbackUnavailable)?;
        let own = self.identities.own(generation).await;
        let own = own.map_err(map_store_error)?;
        let asked = self
            .cloud
            .begin_sign_in(self.card(&own)?)
            .map_err(|_| CloudError::CallbackUnavailable)?;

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
                event: CloudAuditEvent::ConnectRequested,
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

        let return_to = pending.return_to();
        let url = asked.page(&self.sign_in_page, Some(&return_to)).into();
        let attempt_id = {
            let mut tracker = lock_tracker(&self.tracker);
            tracker.next_id += 1;
            tracker.next_id
        };

        let attempt = Attempt {
            id: attempt_id,
            operation_id: operation_id.clone(),
            caller: caller.clone(),
            generation,
            asked,
            key: key_of(&own),
            until: nessa_timer::clock::now() + self.deadline,
            changes: self.changes.clone(),
            tracker: self.tracker.clone(),
            access: self.access.clone(),
            records: self.records.clone(),
            cloud: self.cloud.clone(),
            audit: self.audit.clone(),
            watchers: self.watchers.clone(),
            one_code: self.one_code.clone(),
            hands: self.hands.clone(),
            to_end: self.to_end.clone(),
        };
        let spawned = tokio::spawn(Run::here().carry(async move {
            attempt.waits(&mut *pending).await;
        }));

        {
            let mut tracker = lock_tracker(&self.tracker);
            tracker.slot = AttemptSlot::Waiting(RunningAttempt {
                id: attempt_id,
                operation_id,
                caller,
                generation,
                url,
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

        let kept = self.records.read(generation).await;
        let kept = kept.map_err(map_store_error)?;
        let Some(current) = kept.current() else {
            return self.read_status_for(generation).await;
        };
        let own = self.identities.own(generation).await;
        let own = own.map_err(map_store_error)?;

        let operation_id = random_url_safe(16).map_err(|()| CloudError::StorageUnavailable)?;
        self.audit
            .record(&CloudAuditRecord {
                operation_id: operation_id.clone(),
                caller: caller.clone(),
                event: CloudAuditEvent::DisconnectRequested {
                    account: current.account.clone(),
                },
            })
            .await
            .map_err(|_| CloudError::AuditUnavailable)?;

        let told = TellsWatchers(&self.watchers);
        told.connection_ends().await;
        self.departs(generation, &own, caller.clone()).await;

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

        let left = self.records.change(generation, |kept| kept.signs_out());
        let left = left.await;
        drop(told);
        self.to_end.notify_one();
        if let Err(store_error) = left {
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

    async fn departs(&self, generation: u64, own: &DeviceIdentity, caller: CloudCaller) {
        let Ok(kept) = self.records.read(generation).await else {
            return;
        };
        let Some(current) = kept.current() else {
            return;
        };
        let departing = Departing {
            generation,
            account: current.token.account().to_owned(),
            device: current.token.device().to_owned(),
            calls: self.cloud.with_token(current.token.clone(), key_of(own)),
            caller,
        };
        let departures: Vec<_> = self
            .departures
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .filter_map(Weak::upgrade)
            .collect();
        join_all(departures.iter().map(|one| one.departing(&departing))).await;
    }

    fn card(&self, own: &DeviceIdentity) -> Result<DeviceCard, CloudError> {
        let keys = own.keys.card(&own.device);
        let keys = keys.map_err(|_| CloudError::StorageUnavailable)?;
        Ok(DeviceCard {
            device: keys.device,
            kind: DeviceKind::Computer,
            name: listed_name(self.machine.machine_name()),
            signing: keys.signing,
            sealing: keys.sealing,
        })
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
        let kept = match self.records.read(generation).await {
            Ok(kept) => kept,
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

        Ok(match kept.current() {
            Some(current) => CloudStatusView::Connected {
                account: current.account.clone(),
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

fn is_waiting(tracker: &StdMutex<AttemptTracker>) -> bool {
    matches!(lock_tracker(tracker).slot, AttemptSlot::Waiting(_))
}

fn key_of(own: &DeviceIdentity) -> Arc<SeedKey> {
    Arc::new(SeedKey::new(own.keys.signing.clone()))
}

fn nessa_cloud_caller() -> CloudCaller {
    CloudCaller {
        organization_id: "local".into(),
        principal_id: "nessa-cloud".into(),
        credential_id: "nessa-cloud".into(),
    }
}

struct Attempt {
    id: u64,
    operation_id: String,
    caller: CloudCaller,
    generation: u64,
    asked: PendingSignIn,
    key: Arc<SeedKey>,
    until: nessa_timer::clock::Instant,
    changes: Arc<tokio::sync::Mutex<()>>,
    tracker: Arc<StdMutex<AttemptTracker>>,
    access: Arc<dyn CloudAccess>,
    records: SignInRecords,
    cloud: CloudClient,
    audit: Arc<dyn CloudAudit>,
    watchers: Arc<Watchers>,
    one_code: Arc<tokio::sync::Mutex<()>>,
    hands: Hands,
    to_end: Arc<Notify>,
}

impl Attempt {
    async fn waits(&self, pending: &mut dyn PendingCloudCallback) {
        loop {
            let arrived = nessa_timer::clock::timeout_at(self.until, pending.arrived()).await;
            let (query, reply) = match arrived {
                Ok(Some(arrived)) => arrived,
                Ok(None) => {
                    let cause = CloudEndCause::CallbackOpenFailed;
                    return self.stops(ConnectEnd::Rejected, cause).await;
                }
                Err(_) => {
                    let cause = CloudEndCause::DeadlinePassed;
                    return self.stops(ConnectEnd::Expired, cause).await;
                }
            };
            if query.state.as_deref() != Some(self.asked.state()) {
                let _ = reply.send(CloudCallbackPage::Failed);
                continue;
            }
            let page = match self.settles(query).await {
                Ok(()) => CloudCallbackPage::Connected,
                Err(Unsettled) => CloudCallbackPage::Failed,
            };
            let _ = reply.send(page);
            return;
        }
    }

    async fn stops(&self, end: ConnectEnd, cause: CloudEndCause) {
        let _guard = self.changes.lock().await;
        if self.is_wanted() {
            let _ = self.fails(end, cause).await;
        }
    }

    fn is_wanted(&self) -> bool {
        claim_running_attempt(&self.tracker, self.id)
    }

    async fn fails(&self, end: ConnectEnd, cause: CloudEndCause) -> Result<(), Unsettled> {
        set_failed(&self.tracker, self.generation, end);
        let ended = CloudAuditEvent::ConnectEnded { end, cause };
        let _ = self.records_event(ended).await;
        Err(Unsettled)
    }

    async fn records_event(&self, event: CloudAuditEvent) -> bool {
        let record = CloudAuditRecord {
            operation_id: self.operation_id.clone(),
            caller: self.caller.clone(),
            event,
        };
        self.audit.record(&record).await.is_ok()
    }

    async fn settles(&self, query: CloudCallbackQuery) -> Result<(), Unsettled> {
        let code = {
            let _guard = self.changes.lock().await;
            if !self.is_wanted() {
                return Err(Unsettled);
            }
            match self.code_in(query) {
                Ok(code) => code,
                Err(end) => return self.fails(end, CloudEndCause::BrowserAnswered).await,
            }
        };
        let spent = self.one_code.lock().await;
        if !self.is_wanted() {
            return Err(Unsettled);
        }
        let finished = self.cloud.finish_sign_in(&self.asked, &code, &*self.key);
        let token = match finished.await {
            Ok(finished) => finished.token,
            Err(problem) => {
                drop(spent);
                let (end, cause) = why_unfinished(&problem);
                self.stops(end, cause).await;
                return Err(Unsettled);
            }
        };
        let _in_hands = self.hands.take(&token);
        let written = self.writes_down(&token).await;
        drop(spent);
        let account = match written {
            Ok(()) => self.account_of(&token).await,
            Err(_) => CloudAccount::of(token.account(), None, None),
        };
        let _guard = self.changes.lock().await;
        if !self.is_wanted() {
            return Err(Unsettled);
        }
        if self.access.generation() != Some(self.generation) {
            let cause = CloudEndCause::VaultLocked;
            return self.fails(ConnectEnd::VaultLocked, cause).await;
        }
        if let Err(problem) = written {
            return self.is_not_kept(problem).await;
        }
        let signed_in_by = self.caller.principal_id.clone();
        self.is_used(CloudSignIn {
            token,
            account,
            signed_in_by,
        })
        .await
    }

    fn code_in(&self, query: CloudCallbackQuery) -> Result<SignInCode, ConnectEnd> {
        match (query.error.as_deref(), query.answer) {
            (Some("access_denied"), _) => Err(ConnectEnd::Denied),
            (None, Some(answer)) => {
                let opened = self.asked.open_pasted(&answer);
                opened.map_err(|_| ConnectEnd::Rejected)
            }
            _ => Err(ConnectEnd::Rejected),
        }
    }

    async fn account_of(&self, token: &DeviceToken) -> CloudAccount {
        let calls = self.cloud.with_token(token.clone(), self.key.clone());
        let read = async {
            let me = Target::of(&["accounts", "me"]).ok()?;
            calls.read::<Account>(me).await.ok()
        };
        let known = nessa_timer::clock::timeout(NAMED_WITHIN, read).await;
        let known = known.ok().flatten();
        let known = known.filter(|known| known.account == token.account());
        let (name, email) = known.map_or((None, None), |known| (known.name, known.email));
        CloudAccount::of(token.account(), name, email)
    }

    async fn writes_down(&self, token: &DeviceToken) -> Result<(), StoreError> {
        let written = self.arrives(token).await;
        if written.is_err() {
            self.ends_from_memory(token.clone());
        }
        written
    }

    async fn arrives(&self, token: &DeviceToken) -> Result<(), StoreError> {
        let _guard = self.changes.lock().await;
        let generation = self.access.generation().ok_or(StoreError::Locked)?;
        let kept = self.records.read(generation).await?;
        let told = kept
            .is_of(token.account())
            .then(|| TellsWatchers(&self.watchers));
        if let Some(told) = &told {
            told.connection_ends().await;
        }
        let arrived = token.clone();
        let written = self
            .records
            .change(generation, move |kept| kept.arrives(arrived));
        written.await.map(drop)
    }

    fn ends_from_memory(&self, token: DeviceToken) {
        let (cloud, key) = (self.cloud.clone(), self.key.clone());
        let (access, records) = (self.access.clone(), self.records.clone());
        let to_end = self.to_end.clone();
        tokio::spawn(Run::here().carry(async move {
            loop {
                if let Some(generation) = access.generation() {
                    let left = token.clone();
                    let kept = records.change(generation, move |kept| kept.gives_back(left));
                    if kept.await.is_ok() {
                        to_end.notify_one();
                        return;
                    }
                }
                let Err(problem) = cloud.sign_out(token.clone(), key.clone()).await else {
                    return;
                };
                tracing::warn!(%problem, "a sign-in that could not be written down is still to be ended");
                nessa_timer::clock::sleep(ENDS_AGAIN_AFTER).await;
            }
        }));
    }

    async fn is_not_kept(&self, problem: StoreError) -> Result<(), Unsettled> {
        let (end, cause) = match problem {
            StoreError::Locked => (ConnectEnd::VaultLocked, CloudEndCause::VaultLocked),
            StoreError::Unavailable => (ConnectEnd::StoreUnavailable, CloudEndCause::StoreFailed),
        };
        self.fails(end, cause).await
    }

    async fn is_used(&self, new: CloudSignIn) -> Result<(), Unsettled> {
        let account = new.account.clone();
        if !self
            .records_event(CloudAuditEvent::Connected { account })
            .await
        {
            set_failed(&self.tracker, self.generation, ConnectEnd::AuditUnavailable);
            return Err(Unsettled);
        }
        let told = TellsWatchers(&self.watchers);
        told.connection_ends().await;
        let sign_in = new.token.sign_in().to_owned();
        let taken = self
            .records
            .change(self.generation, move |kept| kept.takes(new));
        let kept = match taken.await {
            Ok(kept) => kept,
            Err(problem) => return self.is_not_kept(problem).await,
        };
        if !kept.uses(&sign_in) {
            return self
                .fails(ConnectEnd::Rejected, CloudEndCause::CloudRefused)
                .await;
        }
        lock_tracker(&self.tracker).slot = AttemptSlot::Idle;
        Ok(())
    }
}

struct Unsettled;

fn why_unfinished(problem: &FinishSignInError) -> (ConnectEnd, CloudEndCause) {
    let refused = (ConnectEnd::Rejected, CloudEndCause::CloudRefused);
    let FinishSignInError::Call(error) = problem else {
        return refused;
    };
    match error.problem() {
        CallProblem::NotReached
        | CallProblem::NoAnswer
        | CallProblem::Unavailable
        | CallProblem::SlowDown { .. } => (
            ConnectEnd::CloudUnreachable,
            CloudEndCause::CloudUnreachable,
        ),
        _ => refused,
    }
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

type Watchers = StdMutex<Vec<Weak<dyn CloudConnectionWatcher>>>;

struct TellsWatchers<'a>(&'a Watchers);

impl TellsWatchers<'_> {
    fn live(&self) -> Vec<Arc<dyn CloudConnectionWatcher>> {
        let mut watchers = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        watchers.retain(|one| one.strong_count() > 0);
        watchers.iter().filter_map(Weak::upgrade).collect()
    }

    async fn connection_ends(&self) {
        let watchers = self.live();
        join_all(watchers.iter().map(|one| one.connection_ends())).await;
    }
}

impl Drop for TellsWatchers<'_> {
    fn drop(&mut self) {
        for watcher in self.live() {
            watcher.connection_changed();
        }
    }
}
