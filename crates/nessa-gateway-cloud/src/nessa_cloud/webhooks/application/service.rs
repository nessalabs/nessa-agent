use std::sync::{Arc, Mutex as StdMutex, OnceLock, Weak};
use std::time::Duration;

use base64::Engine as _;
use nessa_account_sign_in::application::{Over, Pass};
use nessa_auth_ports::application::ports::Clock;
use tokio::sync::{Mutex, Notify};
use zeroize::Zeroizing;

use super::ports::{
    BellSilent, HeldInbox, HeldInboxes, HooksTurnAdmitter, HooksVaultStore, InboxBell,
    InboxProblem, InvitationNews, MadeHook, RingAbout, WebhookSignatures, WebhookTargetResolver,
};
use super::round::{inbox_itself, ties_up_loose_ends, LooseEnd, Round, RoundEnd};
use crate::nessa_cloud::application::{
    CloudAccess, CloudAudit, CloudAuditEvent, CloudAuditRecord, CloudCaller,
    CloudConnectionWatcher, CloudError, StoreError,
};
use crate::nessa_cloud::webhooks::domain::{
    DeadLetterEntry, HookCreator, HookId, HookLabel, HookProblem, HookProvider, HookRecord,
    HookSigningSecret, HooksState, HooksStreamState, Place, TurnBudget, UnfinishedHook,
};

const FIRST_WAIT: Duration = Duration::from_secs(1);
const LONGEST_WAIT: Duration = Duration::from_secs(300);
const ASKS_AT_LEAST_EVERY: Duration = Duration::from_secs(300);
const MOST_TIES: usize = 32;
const PAUSE_AFTER_MANY: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WebhooksError {
    VaultLocked,
    NotConnected,
    InvalidRequest,
    HookLimitReached,
    HookNotFound,
    DeadLetterNotFound,
    Paused,
    UpstreamUnavailable,
    StorageUnavailable,
    AuditUnavailable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HooksListView {
    Locked,
    Disconnected,
    Connected {
        stream_state: HooksStreamState,
        hooks: Vec<HookRecord>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewHook {
    pub label: String,
    pub provider: HookProvider,
    pub conversation_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CreatedHookView {
    pub hook: HookRecord,
    pub new_secret: Option<HookSigningSecret>,
    pub signature_header: &'static str,
}

struct WorkerState {
    active_id: Option<u64>,
    next_id: u64,
    wake_epoch: u64,
    compared: Option<u64>,
    stream_state: HooksStreamState,
}

pub struct WebhookPorts {
    pub access: Arc<dyn CloudAccess>,
    pub inboxes: Arc<dyn HeldInboxes>,
    pub store: Arc<dyn HooksVaultStore>,
    pub signatures: Arc<dyn WebhookSignatures>,
    pub admitter: Arc<dyn HooksTurnAdmitter>,
    pub audit: Arc<dyn CloudAudit>,
    pub clock: Arc<dyn Clock>,
}

pub struct NessaCloudWebhooks {
    self_weak: Weak<Self>,
    ports: WebhookPorts,
    addresses: Mutex<()>,
    changes: Mutex<()>,
    worker: StdMutex<WorkerState>,
    wake: Notify,
    first_wait: Duration,
    target_resolver: StdMutex<Option<Arc<dyn WebhookTargetResolver>>>,
    invitation_news: OnceLock<Arc<dyn InvitationNews>>,
}

impl NessaCloudWebhooks {
    pub fn new(ports: WebhookPorts) -> Arc<Self> {
        Self::with_first_wait(ports, FIRST_WAIT)
    }

    pub fn with_first_wait(ports: WebhookPorts, first_wait: Duration) -> Arc<Self> {
        Arc::new_cyclic(|weak| Self {
            self_weak: weak.clone(),
            ports,
            addresses: Mutex::new(()),
            changes: Mutex::new(()),
            worker: StdMutex::new(WorkerState {
                active_id: None,
                next_id: 0,
                wake_epoch: 0,
                compared: None,
                stream_state: HooksStreamState::Idle,
            }),
            wake: Notify::new(),
            first_wait,
            target_resolver: StdMutex::new(None),
            invitation_news: OnceLock::new(),
        })
    }

    pub fn set_target_resolver(&self, resolver: Arc<dyn WebhookTargetResolver>) {
        *self
            .target_resolver
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(resolver);
    }

    pub fn tells_of_invitations(&self, news: Arc<dyn InvitationNews>) {
        if self.invitation_news.set(news).is_ok() {
            self.connection_changed();
        }
    }

    pub fn stream_state(&self) -> HooksStreamState {
        self.lock_worker().stream_state
    }

    pub async fn list_hooks(self: &Arc<Self>) -> Result<HooksListView, WebhooksError> {
        self.ensure_worker_running();
        let held = match self.held().await {
            Ok(held) => held,
            Err(WebhooksError::VaultLocked) => return Ok(HooksListView::Locked),
            Err(WebhooksError::NotConnected) => return Ok(HooksListView::Disconnected),
            Err(error) => return Err(error),
        };
        let state = self.load(&held).await?;
        Ok(self.shows(state))
    }

    pub async fn create_hook(
        self: &Arc<Self>,
        caller: CloudCaller,
        asked: NewHook,
    ) -> Result<CreatedHookView, WebhooksError> {
        let label = HookLabel::new(asked.label).map_err(|_| WebhooksError::InvalidRequest)?;
        let provider = asked.provider;
        let _one_at_a_time = self.addresses.lock().await;
        let held = self.held().await?;
        let operation_id = random_id(16)?;
        let conversation_id = asked.conversation_id;
        self.record(
            &operation_id,
            &caller,
            CloudAuditEvent::HookCreateRequested {
                provider,
                conversation_id: conversation_id.clone(),
            },
        )
        .await?;
        let made = self
            .makes(&held, &caller, label, provider, &conversation_id)
            .await;
        match made {
            Ok(created) => {
                let told = self
                    .record(
                        &operation_id,
                        &caller,
                        CloudAuditEvent::HookCreated {
                            hook_id: created.hook.hook_id().as_str().to_owned(),
                            provider,
                            conversation_id,
                        },
                    )
                    .await;
                if let Err(error) = told {
                    let hook_id = created.hook.hook_id().clone();
                    let _ = self
                        .change(&held, |state| state.removes_hook(&hook_id))
                        .await;
                    self.wakes();
                    return Err(error);
                }
                self.wakes();
                Ok(created)
            }
            Err((cause, error)) => {
                let _ = self
                    .record(
                        &operation_id,
                        &caller,
                        CloudAuditEvent::HookCreateFailed {
                            provider,
                            conversation_id,
                            cause,
                        },
                    )
                    .await;
                self.wakes();
                Err(error)
            }
        }
    }

    async fn makes(
        &self,
        held: &HeldInbox,
        caller: &CloudCaller,
        label: HookLabel,
        provider: HookProvider,
        conversation_id: &str,
    ) -> Result<CreatedHookView, (&'static str, WebhooksError)> {
        let is_made_elsewhere =
            provider.makes_its_own_secret() || provider.is_signed_by_nessa_cloud();
        let new_secret = if is_made_elsewhere {
            None
        } else {
            let made = self.ports.signatures.new_secret();
            Some(made.map_err(|_| ("entropy_unavailable", WebhooksError::StorageUnavailable))?)
        };
        let asked = UnfinishedHook {
            request: held
                .inbox
                .new_request()
                .map_err(|_| ("entropy_unavailable", WebhooksError::StorageUnavailable))?,
            name: provider.as_str().to_owned(),
        };
        self.change(held, |state| state.begins_hook(asked.clone()))
            .await
            .map_err(|error| ("not_saved", error))?;
        let made = held
            .holding
            .while_it_lasts(held.inbox.make_hook(&asked))
            .await
            .map_err(|over| ("answer_unconfirmed", no_longer(over)))?;
        let MadeHook { hook_id, url } = match made {
            Ok(made) => made,
            Err(problem) => {
                if problem.changed_nothing() {
                    let _ = self
                        .change(held, |state| {
                            state.gives_up_hook(&asked.request);
                            Ok(())
                        })
                        .await;
                }
                return Err((problem.as_str(), from_inbox(problem)));
            }
        };
        let record = HookRecord::new(
            hook_id.clone(),
            label,
            provider,
            conversation_id.to_owned(),
            url,
            new_secret.clone(),
            HookCreator {
                organization_id: caller.organization_id.clone(),
                principal_id: caller.principal_id.clone(),
                credential_id: caller.credential_id.clone(),
            },
            (self.ports.clock.unix_milliseconds() / 1000).max(1),
            None,
            0,
            TurnBudget::empty(),
        );
        let record = match record {
            Ok(record) => record,
            Err(_) => {
                let _ = self
                    .change(held, |state| {
                        state.takes_hook_back(&asked.request, hook_id);
                        Ok(())
                    })
                    .await;
                return Err(("invalid_hook", WebhooksError::UpstreamUnavailable));
            }
        };
        let kept = record.clone();
        self.change(held, |state| {
            if state.finishes_hook(&asked.request, kept) {
                Ok(())
            } else {
                Err(HookProblem::Id)
            }
        })
        .await
        .map_err(|error| match error {
            WebhooksError::InvalidRequest => ("not_saved", WebhooksError::StorageUnavailable),
            error => ("not_saved", error),
        })?;
        Ok(CreatedHookView {
            hook: record,
            new_secret,
            signature_header: provider.required_signature_header(),
        })
    }

    pub async fn set_signing_secret(
        self: &Arc<Self>,
        caller: CloudCaller,
        hook_id: &str,
        secret: String,
    ) -> Result<HooksListView, WebhooksError> {
        let secret = HookSigningSecret::new(secret).map_err(|_| WebhooksError::InvalidRequest)?;
        let _one_at_a_time = self.addresses.lock().await;
        let held = self.held().await?;
        if self.load(&held).await?.hook(hook_id).is_none() {
            return Err(WebhooksError::HookNotFound);
        }
        let given = CloudAuditEvent::HookSecretGiven {
            hook_id: hook_id.to_owned(),
        };
        let operation_id = random_id(16)?;
        self.record(&operation_id, &caller, given).await?;
        let saved = self
            .change(&held, |state| state.gives_secret(hook_id, secret))
            .await;
        if let Err(error) = saved {
            let not_saved = CloudAuditEvent::HookSecretNotSaved {
                hook_id: hook_id.to_owned(),
            };
            let _ = self.record(&operation_id, &caller, not_saved).await;
            return Err(error);
        }
        Ok(self.shows(self.load(&held).await?))
    }

    pub async fn revoke_hook(
        self: &Arc<Self>,
        caller: CloudCaller,
        hook_id_raw: String,
    ) -> Result<HooksListView, WebhooksError> {
        let hook_id = HookId::new(hook_id_raw).map_err(|_| WebhooksError::InvalidRequest)?;
        let _one_at_a_time = self.addresses.lock().await;
        let held = self.held().await?;
        if self.load(&held).await?.hook(hook_id.as_str()).is_none() {
            return Err(WebhooksError::HookNotFound);
        }
        let operation_id = random_id(16)?;
        let named = hook_id.as_str().to_owned();
        self.record(
            &operation_id,
            &caller,
            CloudAuditEvent::HookRevokeRequested {
                hook_id: named.clone(),
            },
        )
        .await?;
        if let Err(error) = self
            .change(&held, |state| state.removes_hook(&hook_id))
            .await
        {
            let failed = CloudAuditEvent::HookRevokeFailed {
                hook_id: named,
                cause: "not_saved",
            };
            let _ = self.record(&operation_id, &caller, failed).await;
            return Err(error);
        }
        self.ties_up(&held).await;
        let state = self.load(&held).await?;
        self.wakes();
        self.record(
            &operation_id,
            &caller,
            CloudAuditEvent::HookRevoked { hook_id: named },
        )
        .await?;
        Ok(self.shows(state))
    }

    pub async fn dead_letters(&self) -> Result<Vec<DeadLetterEntry>, WebhooksError> {
        let held = self.held().await?;
        Ok(self.load(&held).await?.dead_letters)
    }

    pub async fn dismiss_dead_letter(
        &self,
        caller: CloudCaller,
        id: String,
    ) -> Result<Vec<DeadLetterEntry>, WebhooksError> {
        if id.is_empty() || id.chars().any(char::is_control) {
            return Err(WebhooksError::InvalidRequest);
        }
        let held = self.held().await?;
        let _guard = self.changes.lock().await;
        let mut state = self.load(&held).await?;
        if !state.dismisses(&id) {
            return Err(WebhooksError::DeadLetterNotFound);
        }
        let operation_id = random_id(16)?;
        let dismissed = CloudAuditEvent::HookDeadLetterDismissed { entry: id.clone() };
        self.record(&operation_id, &caller, dismissed).await?;
        if let Err(error) = self.saves(&held, &state).await {
            let not_dismissed = CloudAuditEvent::HookDeadLetterNotDismissed { entry: id };
            let _ = self.record(&operation_id, &caller, not_dismissed).await;
            return Err(error);
        }
        Ok(state.dead_letters)
    }

    fn wakes(self: &Arc<Self>) {
        self.ensure_worker_running();
        self.wake.notify_one();
    }

    pub fn ensure_worker_running(self: &Arc<Self>) {
        let mut guard = self.lock_worker();
        guard.wake_epoch = guard.wake_epoch.wrapping_add(1);
        if guard.active_id.is_some() {
            return;
        }
        guard.next_id = guard.next_id.wrapping_add(1);
        let worker_id = guard.next_id;
        guard.active_id = Some(worker_id);
        guard.stream_state = HooksStreamState::Connecting;
        let working = Working {
            hooks: Arc::clone(self),
            worker_id,
        };
        tokio::spawn(nessa_telemetry::background("webhooks", async move {
            working.works().await
        }));
    }

    async fn one_round(&self, held: &HeldInbox, confirmed: &mut Option<Place>) -> RoundEnd {
        self.ties_up_first(held).await;
        let resolver = self
            .target_resolver
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        let ports = &self.ports;
        Round {
            held,
            store: ports.store.as_ref(),
            signatures: ports.signatures.as_ref(),
            admitter: ports.admitter.as_ref(),
            resolver,
            audit: ports.audit.as_ref(),
            clock: ports.clock.as_ref(),
            changes: &self.changes,
        }
        .run(confirmed)
        .await
    }

    async fn work(&self) -> Work {
        let held = match self.held().await {
            Ok(held) => held,
            Err(WebhooksError::NotConnected) => return Work::Nothing,
            Err(_) => return Work::CannotTell,
        };
        match self.load(&held).await {
            Ok(state) if state.has_work() || !self.has_compared(&held) => {
                Work::Held(held, HasWebhooks(true))
            }
            Ok(_) if self.invitation_news.get().is_some() => Work::Held(held, HasWebhooks(false)),
            Ok(_) => Work::Nothing,
            Err(_) => Work::CannotTell,
        }
    }

    fn tells_the_news(&self) {
        if let Some(news) = self.invitation_news.get() {
            news.may_have_changed();
        }
    }

    async fn ties_up_first(&self, held: &HeldInbox) {
        let _one_at_a_time = self.addresses.lock().await;
        self.ties_up(held).await;
    }

    async fn ties_up(&self, held: &HeldInbox) {
        for _ in 0..MOST_TIES {
            if !self.ties_some(held).await.unwrap_or(false) {
                return;
            }
        }
    }

    async fn ties_some(&self, held: &HeldInbox) -> Result<bool, WebhooksError> {
        let state = self.load(held).await?;
        let compares = !self.has_compared(held);
        if !compares && !state.has_loose_ends() {
            return Ok(false);
        }
        let tying = ties_up_loose_ends(held.inbox.as_ref(), &state, compares);
        let tied = held.holding.while_it_lasts(tying).await;
        let tied = tied.map_err(no_longer)?;
        if tied.is_empty() {
            return Ok(false);
        }
        for end in &tied {
            match end {
                LooseEnd::Gone(hook_id) => self.tells_gone(hook_id).await?,
                LooseEnd::Compared(there) => {
                    for hook_id in state.unknown_there(there) {
                        self.tells_gone(hook_id).await?;
                    }
                }
                LooseEnd::Found { .. } | LooseEnd::NeverMade(_) => {}
            }
        }
        let mut has_compared = false;
        self.change(held, |state| {
            for end in tied {
                match end {
                    LooseEnd::Found { request, hook_id } => {
                        state.takes_hook_back(&request, hook_id);
                    }
                    LooseEnd::NeverMade(request) => {
                        state.gives_up_hook(&request);
                    }
                    LooseEnd::Gone(hook_id) => state.hook_is_gone(&hook_id),
                    LooseEnd::Compared(there) => has_compared = state.agrees_with(&there),
                }
            }
            Ok(())
        })
        .await?;
        if has_compared {
            self.lock_worker().compared = Some(held.holding.pass().number());
        }
        Ok(true)
    }

    fn has_compared(&self, held: &HeldInbox) -> bool {
        self.lock_worker().compared == Some(held.holding.pass().number())
    }

    async fn tells_gone(&self, hook_id: &HookId) -> Result<(), WebhooksError> {
        let gone = CloudAuditEvent::HookGoneFromCloud {
            hook_id: hook_id.as_str().to_owned(),
        };
        self.record(hook_id.as_str(), &inbox_itself(), gone).await
    }

    async fn held(&self) -> Result<HeldInbox, WebhooksError> {
        let generation = self.ports.access.generation();
        let generation = generation.ok_or(WebhooksError::VaultLocked)?;
        match self.ports.inboxes.holds().await {
            Ok(Some(held)) if held.holding.generation() == generation => Ok(held),
            Ok(Some(_)) | Err(CloudError::VaultLocked) => Err(WebhooksError::VaultLocked),
            Ok(None) => Err(WebhooksError::NotConnected),
            Err(_) => Err(WebhooksError::StorageUnavailable),
        }
    }

    async fn load(&self, held: &HeldInbox) -> Result<HooksState, WebhooksError> {
        let generation = held.holding.generation();
        let state = self.ports.store.load(generation, &held.owner).await;
        state.map_err(from_store)
    }

    async fn saves(&self, held: &HeldInbox, state: &HooksState) -> Result<(), WebhooksError> {
        held.holding.still().map_err(no_longer)?;
        let generation = held.holding.generation();
        let Err(error) = self.ports.store.save(generation, state).await else {
            return Ok(());
        };
        let is_saved = self.load(held).await.is_ok_and(|saved| saved == *state);
        is_saved.then_some(()).ok_or_else(|| from_store(error))
    }

    async fn change(
        &self,
        held: &HeldInbox,
        change: impl FnOnce(&mut HooksState) -> Result<(), HookProblem>,
    ) -> Result<(), WebhooksError> {
        let _guard = self.changes.lock().await;
        let before = self.load(held).await?;
        let mut state = before.clone();
        change(&mut state).map_err(|problem| match problem {
            HookProblem::LimitReached => WebhooksError::HookLimitReached,
            _ => WebhooksError::InvalidRequest,
        })?;
        if state == before {
            return Ok(());
        }
        self.saves(held, &state).await
    }

    async fn record(
        &self,
        operation_id: &str,
        caller: &CloudCaller,
        event: CloudAuditEvent,
    ) -> Result<(), WebhooksError> {
        let record = CloudAuditRecord {
            operation_id: operation_id.to_owned(),
            caller: caller.clone(),
            event,
        };
        let told = self.ports.audit.record(&record).await;
        told.map_err(|_| WebhooksError::AuditUnavailable)
    }

    fn shows(&self, state: HooksState) -> HooksListView {
        HooksListView::Connected {
            stream_state: if state.has_work() {
                self.stream_state()
            } else {
                HooksStreamState::Idle
            },
            hooks: state.hooks,
        }
    }

    fn epoch(&self, worker_id: u64) -> Option<u64> {
        let guard = self.lock_worker();
        (guard.active_id == Some(worker_id)).then_some(guard.wake_epoch)
    }

    fn retires(&self, worker_id: u64, seen_epoch: u64) -> bool {
        let mut guard = self.lock_worker();
        if guard.active_id != Some(worker_id) {
            return true;
        }
        if guard.wake_epoch != seen_epoch {
            return false;
        }
        guard.active_id = None;
        guard.stream_state = HooksStreamState::Idle;
        true
    }

    fn shows_state(&self, worker_id: u64, next: HooksStreamState) {
        let mut guard = self.lock_worker();
        if guard.active_id == Some(worker_id) {
            guard.stream_state = next;
        }
    }

    fn lock_worker(&self) -> std::sync::MutexGuard<'_, WorkerState> {
        self.worker
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

struct HasWebhooks(bool);

enum Work {
    Held(HeldInbox, HasWebhooks),
    Nothing,
    CannotTell,
}

struct Working {
    hooks: Arc<NessaCloudWebhooks>,
    worker_id: u64,
}

impl Drop for Working {
    fn drop(&mut self) {
        let mut guard = self.hooks.lock_worker();
        if guard.active_id == Some(self.worker_id) {
            guard.active_id = None;
            guard.stream_state = HooksStreamState::Idle;
        }
    }
}

impl Working {
    async fn works(self) {
        let mut reopens_after = self.hooks.first_wait;
        let mut looks_after = self.hooks.first_wait;
        while let Some(epoch) = self.hooks.epoch(self.worker_id) {
            let held = match self.hooks.work().await {
                Work::Held(held, _) => held,
                Work::Nothing => {
                    if self.hooks.retires(self.worker_id, epoch) {
                        return;
                    }
                    continue;
                }
                Work::CannotTell => {
                    self.shows(HooksStreamState::Idle);
                    tokio::select! {
                        () = nessa_timer::clock::sleep(looks_after) => {}
                        () = self.hooks.wake.notified() => {}
                    }
                    looks_after = (looks_after * 2).min(LONGEST_WAIT);
                    continue;
                }
            };
            looks_after = self.hooks.first_wait;
            self.hooks.ties_up_first(&held).await;
            if matches!(self.hooks.work().await, Work::Nothing) {
                continue;
            }
            let pass = held.holding.pass().clone();
            let inbox = held.inbox.clone();
            drop(held);
            self.shows(HooksStreamState::Connecting);
            let mut bell = tokio::select! {
                opened = inbox.bell() => opened.ok(),
                () = pass.leaves() => continue,
            };
            self.shows(if bell.is_some() {
                HooksStreamState::Live
            } else {
                HooksStreamState::Reconnecting
            });
            let end = self.follows(&pass, &mut bell, &mut reopens_after).await;
            if end == Followed::Broke {
                self.shows(HooksStreamState::Reconnecting);
                tokio::select! {
                    () = nessa_timer::clock::sleep(reopens_after) => {}
                    () = pass.leaves() => {}
                }
                reopens_after = (reopens_after * 2).min(LONGEST_WAIT);
            }
        }
    }

    async fn follows(
        &self,
        pass: &Pass,
        bell: &mut Option<Box<dyn InboxBell>>,
        reopens_after: &mut Duration,
    ) -> Followed {
        let hooks = &self.hooks;
        let mut tries_after = hooks.first_wait;
        let mut confirmed: Option<Place> = None;
        loop {
            let Work::Held(held, HasWebhooks(has_webhooks)) = hooks.work().await else {
                return Followed::Ended;
            };
            if held.holding.pass().number() != pass.number() {
                return Followed::Ended;
            }
            let end = if has_webhooks {
                hooks.one_round(&held, &mut confirmed).await
            } else {
                RoundEnd::NothingLeft
            };
            drop(held);
            let waits = match end {
                RoundEnd::Pause => {
                    nessa_timer::clock::sleep(PAUSE_AFTER_MANY).await;
                    continue;
                }
                RoundEnd::NothingLeft => {
                    tries_after = hooks.first_wait;
                    if bell.is_none() {
                        return Followed::Broke;
                    }
                    ASKS_AT_LEAST_EVERY
                }
                RoundEnd::Later => {
                    let now = tries_after;
                    tries_after = (tries_after * 2).min(LONGEST_WAIT);
                    now
                }
            };
            let waited = nessa_timer::clock::sleep(waits);
            tokio::pin!(waited);
            loop {
                let heard = tokio::select! {
                    heard = listens(bell) => heard,
                    () = pass.leaves() => return Followed::Ended,
                    () = hooks.wake.notified() => Ok(RingAbout::Webhooks),
                    () = &mut waited => {
                        *reopens_after = hooks.first_wait;
                        Ok(RingAbout::Webhooks)
                    }
                };
                match heard {
                    Ok(RingAbout::Invitations) => hooks.tells_the_news(),
                    Ok(RingAbout::Unknown) => {}
                    Ok(RingAbout::Anything) => {
                        hooks.tells_the_news();
                        break;
                    }
                    Ok(RingAbout::Webhooks) => break,
                    Err(_) => return Followed::Broke,
                }
            }
        }
    }

    fn shows(&self, next: HooksStreamState) {
        self.hooks.shows_state(self.worker_id, next);
    }
}

#[derive(PartialEq, Eq)]
enum Followed {
    Ended,
    Broke,
}

async fn listens(bell: &mut Option<Box<dyn InboxBell>>) -> Result<RingAbout, BellSilent> {
    match bell {
        Some(bell) => bell.rings().await,
        None => std::future::pending().await,
    }
}

impl CloudConnectionWatcher for NessaCloudWebhooks {
    fn connection_changed(&self) {
        let Some(this) = self.self_weak.upgrade() else {
            return;
        };
        if tokio::runtime::Handle::try_current().is_ok() {
            this.wakes();
        }
    }
}

fn no_longer(over: Over) -> WebhooksError {
    match over {
        Over::VaultLocked => WebhooksError::VaultLocked,
        Over::SignedOut => WebhooksError::NotConnected,
    }
}

fn from_store(error: StoreError) -> WebhooksError {
    match error {
        StoreError::Locked => WebhooksError::VaultLocked,
        StoreError::Unavailable => WebhooksError::StorageUnavailable,
    }
}

fn from_inbox(problem: InboxProblem) -> WebhooksError {
    match problem {
        InboxProblem::LimitReached => WebhooksError::HookLimitReached,
        InboxProblem::Paused => WebhooksError::Paused,
        InboxProblem::SignedOut => WebhooksError::NotConnected,
        InboxProblem::Refused => WebhooksError::InvalidRequest,
        InboxProblem::Gone | InboxProblem::Unreachable | InboxProblem::Unconfirmed => {
            WebhooksError::UpstreamUnavailable
        }
    }
}

fn random_id(byte_len: usize) -> Result<String, WebhooksError> {
    let mut buffer = Zeroizing::new(vec![0u8; byte_len]);
    getrandom::fill(&mut buffer).map_err(|_| WebhooksError::StorageUnavailable)?;
    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(buffer.as_slice()))
}
