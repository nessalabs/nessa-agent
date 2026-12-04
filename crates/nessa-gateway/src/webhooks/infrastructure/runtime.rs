//! Concrete product command owner. Caller loss does not cancel admitted work.
#[path = "runtime/delivery.rs"]
mod delivery;
use crate::conversation::application::ConversationError;
pub use delivery::DeliveryDependencies;
use delivery::PendingSettlement;
use futures_util::FutureExt;
use nessa_auth::adapters::local::LocalCredentialStore;
use nessa_auth::application::{
    credential_admin::{
        CredentialAdmin, CredentialAdminError, IssueCredentialOutcome, IssueCredentialRequest,
        ListCredentialsRequest, RevokeCredentialOutcome, RevokeCredentialRequest,
    },
    dto::CredentialMetadataDto,
    ports::{AccessError, AccessReader, Clock, PortFuture},
};
use nessa_auth::domain::{CredentialId, IssuanceCause, PrincipalId};
use nessa_protocol::protocol::{
    WebhookNativeMutations, WebhookPendingOutcome, WebhookRefusal, WebhookStatus,
};
use nessa_webhooks::application::{
    ExpiryObserver, ObserveRegistrationStop, OutboxError, RegisterWebhook, RegistrationConfig,
    RegistrationFailure, RegistrationIntent, StopObservationResult, MAX_OUTBOX_WORKERS,
    MAX_REGISTRATIONS, POST_DEADLINE,
};
use nessa_webhooks::infrastructure::SqlOutbox;
use std::collections::HashMap;
use std::fmt::{Debug, Formatter, Result as FmtResult};
use std::future::Future;
use std::panic::AssertUnwindSafe;
#[cfg(any(test, feature = "test-support"))]
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use tokio::sync::{oneshot, Mutex as AsyncMutex, Notify, Semaphore};
use tokio::task::{JoinHandle, JoinSet};
use uuid::Uuid;

#[derive(Clone)]
pub struct ConfiguredWebhook {
    pub principal: PrincipalId,
    pub registration: RegistrationConfig,
}
impl Debug for ConfiguredWebhook {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        f.debug_struct("ConfiguredWebhook")
            .field("principal", &self.principal)
            .finish_non_exhaustive()
    }
}
struct Commands {
    accepting: bool,
    failed: bool,
    jobs: JoinSet<bool>,
    delivery: Option<JoinHandle<Result<(), CredentialAdminError>>>,
    cleanup: Option<Arc<AsyncMutex<Cleanup>>>,
}
struct Cleanup {
    job: Option<JoinHandle<Result<(), CredentialAdminError>>>,
    result: Option<Result<(), CredentialAdminError>>,
}
impl Commands {
    fn reap(&mut self) {
        while let Some(done) = self.jobs.try_join_next() {
            if !matches!(done, Ok(true)) {
                self.failed = true;
                self.accepting = false;
            }
        }
    }
}
struct Owner {
    configurations: HashMap<String, RegistrationConfig>,
    base: Arc<dyn CredentialAdmin>,
    credentials: Arc<LocalCredentialStore>,
    store: Arc<SqlOutbox>,
    clock: Arc<dyn Clock>,
    issuance: AsyncMutex<()>,
    commands: Mutex<Commands>,
    ordinary: Arc<Semaphore>,
    controls: Arc<Semaphore>,
    wake: Notify,
    known: Mutex<Option<PendingSettlement>>,
    next_registration: Mutex<Option<Uuid>>,
    last_refusal: Mutex<Option<WebhookRefusal>>,
    source: OnceLock<DeliveryDependencies>,
    #[cfg(any(test, feature = "test-support"))]
    delivery_cycles: AtomicU64,
    #[cfg(any(test, feature = "test-support"))]
    cycle_finished: Notify,
    #[cfg(any(test, feature = "test-support"))]
    dispatch_deadline: Notify,
}
#[derive(Clone)]
pub struct WebhookRuntime {
    owner: Arc<Owner>,
}
impl WebhookRuntime {
    pub fn new(
        configurations: Vec<ConfiguredWebhook>,
        base: Arc<dyn CredentialAdmin>,
        credentials: Arc<LocalCredentialStore>,
        store: Arc<SqlOutbox>,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, OutboxError> {
        if configurations.len() > MAX_REGISTRATIONS {
            return Err(OutboxError::Capacity);
        }
        let mut selected = HashMap::new();
        for config in configurations {
            if selected
                .insert(config.principal.as_str().to_owned(), config.registration)
                .is_some()
            {
                return Err(OutboxError::Invalid);
            }
        }
        Ok(Self {
            owner: Arc::new(Owner {
                configurations: selected,
                base,
                credentials,
                store,
                clock,
                issuance: AsyncMutex::new(()),
                commands: Mutex::new(Commands {
                    accepting: true,
                    failed: false,
                    jobs: JoinSet::new(),
                    delivery: None,
                    cleanup: None,
                }),
                ordinary: Arc::new(Semaphore::new(MAX_OUTBOX_WORKERS)),
                controls: Arc::new(Semaphore::new(MAX_OUTBOX_WORKERS)),
                wake: Notify::new(),
                known: Mutex::new(None),
                next_registration: Mutex::new(None),
                last_refusal: Mutex::new(None),
                source: OnceLock::new(),
                #[cfg(any(test, feature = "test-support"))]
                delivery_cycles: AtomicU64::new(0),
                #[cfg(any(test, feature = "test-support"))]
                cycle_finished: Notify::new(),
                #[cfg(any(test, feature = "test-support"))]
                dispatch_deadline: Notify::new(),
            }),
        })
    }
    #[cfg(any(test, feature = "test-support"))]
    pub fn ordinary_in_flight(&self) -> usize {
        MAX_OUTBOX_WORKERS - self.owner.ordinary.available_permits()
    }
    pub fn start_delivery(
        &self,
        dependencies: DeliveryDependencies,
    ) -> Result<(), CredentialAdminError> {
        let mut commands = self
            .owner
            .commands
            .lock()
            .map_err(|_| CredentialAdminError::Unavailable)?;
        commands.reap();
        if !commands.accepting || commands.delivery.is_some() {
            return Err(CredentialAdminError::Unavailable);
        }
        self.owner
            .source
            .set(dependencies.clone())
            .map_err(|_| CredentialAdminError::Unavailable)?;
        let this = self.clone();
        commands.delivery = Some(tokio::spawn(async move {
            let result = AssertUnwindSafe(this.delivery_loop(dependencies))
                .catch_unwind()
                .await
                .unwrap_or(Err(CredentialAdminError::Unavailable));
            if result.is_err() {
                if let Ok(mut commands) = this.owner.commands.lock() {
                    commands.failed = true;
                    commands.accepting = false;
                }
            }
            result
        }));
        Ok(())
    }
    /// Same canonical source and capacity as the supervised sender. The caller
    /// supplies current owner authority, not a webhook or paired-reader grant.
    pub async fn owner_head(
        &self,
        selected: crate::conversation::application::PrincipalRecordScope,
        lease: crate::conversation::application::RecordReadLease,
    ) -> Result<crate::conversation::application::RecordReadResponse, ConversationError> {
        use crate::conversation::application::{
            RecordReadLease, RecordReadOperation, RecordReadValue,
        };
        let dependencies = self.owner.source.get().ok_or(ConversationError::Metadata)?;
        let permit = dependencies
            .capacity
            .clone()
            .try_acquire_owned()
            .map_err(|_| ConversationError::Metadata)?;
        let ownership = Arc::new(Mutex::new((lease, permit)));
        let mut response = dependencies
            .source
            .read_principal(
                selected.clone(),
                RecordReadOperation::Head,
                RecordReadLease::new(ownership.clone()),
            )
            .await
            .map_err(|_| ConversationError::Metadata)?;
        let RecordReadValue::Head(head) = &response.value else {
            return Err(ConversationError::Metadata);
        };
        selected
            .validate(&head.scope)
            .map_err(|_| ConversationError::Metadata)?;
        response.lease = RecordReadLease::new((ownership, response.lease));
        Ok(response)
    }
    #[cfg(any(test, feature = "test-support"))]
    pub fn completed_delivery_cycles(&self) -> u64 {
        self.owner.delivery_cycles.load(Ordering::SeqCst)
    }
    #[cfg(any(test, feature = "test-support"))]
    pub async fn after_delivery_cycle(&self, prior: u64) {
        loop {
            let changed = self.owner.cycle_finished.notified();
            if self.completed_delivery_cycles() > prior {
                return;
            }
            changed.await;
        }
    }
    #[cfg(any(test, feature = "test-support"))]
    pub fn wake_delivery(&self) {
        self.owner.wake.notify_one();
    }
    #[cfg(any(test, feature = "test-support"))]
    pub async fn after_dispatch_deadline(&self) {
        self.owner.dispatch_deadline.notified().await;
    }
    pub fn store(&self) -> &SqlOutbox {
        &self.owner.store
    }
    /// Read-only process-local facts. No database work, publication, authority
    /// decision or acknowledgement occurs while reporting this snapshot.
    pub fn status(&self) -> WebhookStatus {
        // No path holds known while acquiring commands. Keep these read-only
        // guards through the pin sample so pending and admission are coherent.
        let commands = self
            .owner
            .commands
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let known = self
            .owner
            .known
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let pending_outcome = known
            .as_ref()
            .map(PendingSettlement::status)
            .unwrap_or(WebhookPendingOutcome::None);
        let native_mutations = if !commands.accepting || commands.failed {
            WebhookNativeMutations::Stopped
        } else if self.owner.store.attempt_pending() {
            WebhookNativeMutations::TemporarilyUnavailable
        } else {
            WebhookNativeMutations::Available
        };
        WebhookStatus {
            pending_outcome,
            native_mutations,
            last_refusal: *self
                .owner
                .last_refusal
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        }
    }
    pub fn credentials(&self) -> &LocalCredentialStore {
        &self.owner.credentials
    }
    pub async fn is_webhook(
        &self,
        credential: &CredentialId,
    ) -> Result<bool, CredentialAdminError> {
        match self.owner.credentials.read(credential).await {
            Ok(snapshot) if snapshot.credential.id() == credential => {
                Ok(snapshot.origin.cause() == IssuanceCause::WebhookIssue)
            }
            Err(AccessError::InvalidCredential) => Ok(false),
            _ => Err(CredentialAdminError::Unavailable),
        }
    }
    async fn owned<T: Send + 'static>(
        &self,
        control: bool,
        work: impl Future<Output = Result<T, CredentialAdminError>> + Send + 'static,
    ) -> Result<T, CredentialAdminError> {
        let capacity = if control {
            &self.owner.controls
        } else {
            &self.owner.ordinary
        };
        let permit = capacity
            .clone()
            .try_acquire_owned()
            .map_err(|_| CredentialAdminError::Capacity)?;
        let (send, receive) = oneshot::channel();
        {
            let mut commands = self
                .owner
                .commands
                .lock()
                .map_err(|_| CredentialAdminError::Unavailable)?;
            commands.reap();
            if !commands.accepting {
                return Err(CredentialAdminError::Unavailable);
            }
            let owner = self.owner.clone();
            commands.jobs.spawn(async move {
                let _permit = permit;
                match AssertUnwindSafe(work).catch_unwind().await {
                    Ok(result) => {
                        owner.wake.notify_one();
                        let _ = send.send(result);
                        true
                    }
                    Err(_) => {
                        // Failure is visible before the response can wake a
                        // racing caller. Reaping task exit is too late.
                        if let Ok(mut commands) = owner.commands.lock() {
                            commands.failed = true;
                            commands.accepting = false;
                        }
                        let _ = send.send(Err(CredentialAdminError::Unavailable));
                        false
                    }
                }
            });
        }
        receive
            .await
            .map_err(|_| CredentialAdminError::Unavailable)?
    }
    /// Retain an admitted registered-principal grant mutation through its
    /// original native completion. This does not replace its authorization.
    pub async fn retain_grant<T: Send + 'static>(
        &self,
        control: bool,
        work: impl Future<Output = Result<T, ConversationError>> + Send + 'static,
    ) -> Result<T, ConversationError> {
        self.owned(control, async move { Ok(work.await) })
            .await
            .map_err(|_| ConversationError::Metadata)?
    }

    async fn issue_command(
        &self,
        request: IssueCredentialRequest,
    ) -> Result<IssueCredentialOutcome, CredentialAdminError> {
        let _issuance = self.owner.issuance.lock().await;
        // Retained history selects the command route even after seed removal.
        // Unknown history is not evidence that this is an ordinary principal.
        let originals = self.settled_intents().await?;
        let has_history = originals
            .iter()
            .any(|intent| intent.issue.principal.id == request.principal.id);
        let config = self
            .owner
            .configurations
            .get(&request.principal.id)
            .cloned()
            .or_else(|| {
                originals
                    .iter()
                    .find(|intent| {
                        intent.issue.principal.id == request.principal.id
                            && intent.issue.issuer_principal_id == request.issuer_principal_id
                            && intent.issue.request_id == request.request_id
                    })
                    .map(|intent| intent.config.clone())
            });
        for original in &originals {
            if original.issue.principal.id == request.principal.id
                && (original.issue.issuer_principal_id != request.issuer_principal_id
                    || original.issue.request_id != request.request_id)
            {
                let credential = CredentialId::new(&original.issue.credential_id)
                    .map_err(|_| CredentialAdminError::Unavailable)?;
                // An uninstalled reservation still owns an uncertain issuance.
                // Installed history can outlive its stopped registration, but
                // only the canonical credential observation may stop it.
                if !self
                    .owner
                    .store
                    .has_installed_intent(original.id, credential.clone())
                    .await
                    .map_err(store_error)?
                {
                    return Err(CredentialAdminError::Conflict);
                }
                let observed = ObserveRegistrationStop {
                    credentials: self.owner.credentials.as_ref(),
                    stops: self.owner.store.as_ref(),
                    clock: self.owner.clock.as_ref(),
                }
                .execute(
                    &credential,
                    ExpiryObserver::Owner(
                        PrincipalId::new(&request.issuer_principal_id)
                            .map_err(|_| CredentialAdminError::Unavailable)?,
                    ),
                )
                .await
                .map_err(|_| CredentialAdminError::Unavailable)?;
                if observed == StopObservationResult::NoStopObserved {
                    return Err(CredentialAdminError::Conflict);
                }
            }
        }
        let Some(config) = config else {
            return if has_history {
                Err(CredentialAdminError::Conflict)
            } else {
                self.owner.base.issue(request).await
            };
        };
        let registered = RegisterWebhook {
            credentials: self.owner.base.as_ref(),
            admission: self.owner.credentials.as_ref(),
            intents: self.owner.store.as_ref(),
            stops: self.owner.store.as_ref(),
            clock: self.owner.clock.as_ref(),
        }
        .execute(RegistrationIntent {
            id: Uuid::new_v4(),
            issue: request,
            config,
            observed_at_ms: self.owner.clock.unix_milliseconds(),
        })
        .await
        .map_err(registration_error)?;
        Ok(IssueCredentialOutcome::ExistingSecretUnavailable {
            metadata: registered.credential,
            transitions: registered.transitions,
        })
    }
    /// The retained registration intents, read once no delivery attempt is
    /// in flight. An attempt refuses every outbox read at once while its POST
    /// runs, and issuing for an ordinary person needs this read to tell it
    /// from a webhook's, so it waits for the attempt (bounded by two POST
    /// deadlines) instead of refusing the person's credential.
    async fn settled_intents(&self) -> Result<Vec<RegistrationIntent>, CredentialAdminError> {
        let store = &self.owner.store;
        let read = async {
            loop {
                match store.intents().await {
                    Err(OutboxError::Unavailable) if store.attempt_pending() => {
                        store.attempt_settled().await;
                    }
                    read => return read,
                }
            }
        };
        tokio::time::timeout(2 * POST_DEADLINE, read)
            .await
            .map_err(|_| CredentialAdminError::Unavailable)?
            .map_err(store_error)
    }

    /// Reconcile original private inputs before product/source admission starts.
    pub async fn recover(&self) -> Result<(), CredentialAdminError> {
        let this = self.clone();
        self.owned(false, async move {
            let _issuance = this.owner.issuance.lock().await;
            nessa_webhooks::application::Outbox::recover(
                this.owner.store.as_ref(),
                this.owner.clock.unix_milliseconds(),
            )
            .await
            .map_err(store_error)?;
            let originals = this.owner.store.intents().await.map_err(store_error)?;
            for intent in originals {
                let credential = CredentialId::new(&intent.issue.credential_id)
                    .map_err(|_| CredentialAdminError::Unavailable)?;
                if this
                    .owner
                    .store
                    .registration(credential.clone())
                    .await
                    .map_err(store_error)?
                    .is_none()
                {
                    match (RegisterWebhook {
                        credentials: this.owner.base.as_ref(),
                        admission: this.owner.credentials.as_ref(),
                        intents: this.owner.store.as_ref(),
                        stops: this.owner.store.as_ref(),
                        clock: this.owner.clock.as_ref(),
                    })
                    .execute(intent)
                    .await
                    {
                        Ok(_) | Err(RegistrationFailure::Stopped) => {}
                        Err(error) => return Err(registration_error(error)),
                    }
                }
                (ObserveRegistrationStop {
                    credentials: this.owner.credentials.as_ref(),
                    stops: this.owner.store.as_ref(),
                    clock: this.owner.clock.as_ref(),
                })
                .execute(&credential, ExpiryObserver::Restart)
                .await
                .map_err(|_| CredentialAdminError::Unavailable)?;
            }
            Ok(())
        })
        .await
    }
    /// Every observer shares one retained physical drain. Cancelling an
    /// observer leaves both the drain task and its join handle with this owner.
    pub async fn shutdown(&self) -> Result<(), CredentialAdminError> {
        let cleanup = {
            let mut commands = self
                .owner
                .commands
                .lock()
                .map_err(|_| CredentialAdminError::Unavailable)?;
            commands.reap();
            if let Some(cleanup) = &commands.cleanup {
                cleanup.clone()
            } else {
                commands.accepting = false;
                let jobs = std::mem::take(&mut commands.jobs);
                let delivery = commands.delivery.take();
                self.owner.wake.notify_one();
                let failed = commands.failed;
                let this = self.clone();
                let cleanup = Arc::new(AsyncMutex::new(Cleanup {
                    job: Some(tokio::spawn(async move {
                        this.drain_commands(jobs, delivery, failed).await
                    })),
                    result: None,
                }));
                commands.cleanup = Some(cleanup.clone());
                cleanup
            }
        };
        let mut cleanup = cleanup.lock().await;
        if let Some(result) = &cleanup.result {
            return *result;
        }
        let result = match cleanup.job.as_mut() {
            Some(job) => job.await.unwrap_or(Err(CredentialAdminError::Unavailable)),
            None => Err(CredentialAdminError::Unavailable),
        };
        cleanup.result = Some(result);
        cleanup.job = None;
        result
    }
    async fn drain_commands(
        &self,
        mut jobs: JoinSet<bool>,
        delivery: Option<JoinHandle<Result<(), CredentialAdminError>>>,
        mut failed: bool,
    ) -> Result<(), CredentialAdminError> {
        if let Some(delivery) = delivery {
            if !matches!(delivery.await, Ok(Ok(()))) {
                failed = true;
            }
        }
        if self.settle_known().await.is_err() {
            failed = true;
        }
        while let Some(done) = jobs.join_next().await {
            if !matches!(done, Ok(true)) {
                failed = true;
            }
        }
        for intent in self.owner.store.intents().await.map_err(store_error)? {
            let credential = CredentialId::new(&intent.issue.credential_id)
                .map_err(|_| CredentialAdminError::Unavailable)?;
            if self
                .owner
                .store
                .registration(credential)
                .await
                .map_err(store_error)?
                .is_none()
            {
                failed = true;
            }
        }
        if failed {
            Err(CredentialAdminError::Unavailable)
        } else {
            Ok(())
        }
    }
}
impl CredentialAdmin for WebhookRuntime {
    fn issue<'a>(
        &'a self,
        request: IssueCredentialRequest,
    ) -> PortFuture<'a, IssueCredentialOutcome, CredentialAdminError> {
        let this = self.clone();
        Box::pin(async move {
            self.owned(false, async move { this.issue_command(request).await })
                .await
        })
    }
    fn list<'a>(
        &'a self,
        request: ListCredentialsRequest,
    ) -> PortFuture<'a, Vec<CredentialMetadataDto>, CredentialAdminError> {
        self.owner.base.list(request)
    }
    fn revoke<'a>(
        &'a self,
        request: RevokeCredentialRequest,
    ) -> PortFuture<'a, RevokeCredentialOutcome, CredentialAdminError> {
        let this = self.clone();
        Box::pin(async move {
            self.owned(true, async move {
                let credential = CredentialId::new(&request.credential_id)
                    .map_err(|_| CredentialAdminError::Conflict)?;
                let outcome = this.owner.base.revoke(request).await?;
                let stopped = (ObserveRegistrationStop {
                    credentials: this.owner.credentials.as_ref(),
                    stops: this.owner.store.as_ref(),
                    clock: this.owner.clock.as_ref(),
                })
                .execute(&credential, ExpiryObserver::Restart)
                .await
                .map_err(|_| CredentialAdminError::Unavailable)?;
                if stopped != StopObservationResult::StopAcknowledged {
                    return Err(CredentialAdminError::Unavailable);
                }
                Ok(outcome)
            })
            .await
        })
    }
}
fn store_error(error: OutboxError) -> CredentialAdminError {
    match error {
        OutboxError::Conflict => CredentialAdminError::Conflict,
        OutboxError::Capacity => CredentialAdminError::Capacity,
        _ => CredentialAdminError::Unavailable,
    }
}
fn registration_error(error: RegistrationFailure) -> CredentialAdminError {
    match error {
        RegistrationFailure::Auth(error) => error,
        RegistrationFailure::Store(error) => store_error(error),
        RegistrationFailure::OriginRecoveryRequired => CredentialAdminError::OriginRecoveryRequired,
        _ => CredentialAdminError::Unavailable,
    }
}

#[cfg(test)]
#[path = "../../../tests/webhooks/infrastructure/runtime.rs"]
mod tests;
