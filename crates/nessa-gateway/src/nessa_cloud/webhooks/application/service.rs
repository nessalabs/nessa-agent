use std::collections::BTreeSet;
use std::sync::{Arc, Mutex as StdMutex, Weak};
use std::time::Duration;

use base64::Engine as _;
use nessa_auth::application::ports::Clock;
use tokio::sync::Notify;
use zeroize::Zeroizing;

use crate::nessa_cloud::application::{
    CloudAccess, CloudAudit, CloudAuditEvent, CloudAuditRecord, CloudCaller,
    CloudConnectionWatcher, CloudError, NessaCloudConnections, StoreError,
};
use crate::nessa_cloud::domain::{VerifiedCloudConnection, MAX_EXPIRES_AT_SECONDS};
use crate::nessa_cloud::webhooks::domain::{
    DeadLetterEntry, DeadLetterReason, HookCreator, HookId, HookLabel, HookProblem, HookProvider,
    HookRecord, HooksStateSnapshot, HooksStreamState, InboxKeyRing, QuotaSummary, TurnBudget,
    HOOK_MAX_WAKE_DRAIN, MAX_CLOUD_HOOKS,
};

use super::ports::{
    ControlPlaneError, EnvelopeOpenError, HooksControlClient, HooksKeyMaterial,
    HooksStreamConnector, HooksTurnAdmitter, HooksVaultStore, SealedInboxDelivery,
    TurnAdmissionError, WebhookTargetResolver,
};

const INITIAL_BACKOFF: Duration = Duration::from_secs(1);
const MAX_BACKOFF: Duration = Duration::from_secs(30);
const WAKE_DRAIN_PAUSE: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WebhooksError {
    VaultLocked,
    NotConnected,
    TokenExpired,
    InvalidRequest,
    HookLimitReached,
    HookNotFound,
    DeadLetterNotFound,
    QuotaExceeded,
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
pub struct CreatedHookView {
    pub hook: HookRecord,
    pub signing_secret_hex: Zeroizing<String>,
    pub signature_header: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ActiveHooksOwner {
    generation: u64,
    user_id: String,
    hooks_url: String,
}

impl ActiveHooksOwner {
    fn from_connection(generation: u64, connection: &VerifiedCloudConnection) -> Self {
        Self {
            generation,
            user_id: connection.account().user_id().to_owned(),
            hooks_url: connection.hooks_url().to_owned(),
        }
    }
}

struct WorkerState {
    active_id: Option<u64>,
    next_id: u64,
    wake_epoch: u64,
    stream_state: HooksStreamState,
    task: Option<tokio::task::AbortHandle>,
}

pub struct NessaCloudWebhooks {
    self_weak: Weak<Self>,
    access: Arc<dyn CloudAccess>,
    connections: Arc<NessaCloudConnections>,
    store: Arc<dyn HooksVaultStore>,
    crypto: Arc<dyn HooksKeyMaterial>,
    control: Arc<dyn HooksControlClient>,
    connector: Arc<dyn HooksStreamConnector>,
    admitter: Arc<dyn HooksTurnAdmitter>,
    audit: Arc<dyn CloudAudit>,
    clock: Arc<dyn Clock>,
    changes: Arc<tokio::sync::Mutex<()>>,
    worker: Arc<StdMutex<WorkerState>>,
    wake: Arc<Notify>,
    backoff_initial: Duration,
    target_resolver: StdMutex<Option<Arc<dyn WebhookTargetResolver>>>,
}

impl NessaCloudWebhooks {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        access: Arc<dyn CloudAccess>,
        connections: Arc<NessaCloudConnections>,
        store: Arc<dyn HooksVaultStore>,
        crypto: Arc<dyn HooksKeyMaterial>,
        control: Arc<dyn HooksControlClient>,
        connector: Arc<dyn HooksStreamConnector>,
        admitter: Arc<dyn HooksTurnAdmitter>,
        audit: Arc<dyn CloudAudit>,
        clock: Arc<dyn Clock>,
    ) -> Arc<Self> {
        Self::new_with_backoff(
            access,
            connections,
            store,
            crypto,
            control,
            connector,
            admitter,
            audit,
            clock,
            INITIAL_BACKOFF,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn new_with_backoff(
        access: Arc<dyn CloudAccess>,
        connections: Arc<NessaCloudConnections>,
        store: Arc<dyn HooksVaultStore>,
        crypto: Arc<dyn HooksKeyMaterial>,
        control: Arc<dyn HooksControlClient>,
        connector: Arc<dyn HooksStreamConnector>,
        admitter: Arc<dyn HooksTurnAdmitter>,
        audit: Arc<dyn CloudAudit>,
        clock: Arc<dyn Clock>,
        backoff_initial: Duration,
    ) -> Arc<Self> {
        let connections_for_watcher = connections.clone();
        let service = Arc::new_cyclic(|weak| Self {
            self_weak: weak.clone(),
            access,
            connections,
            store,
            crypto,
            control,
            connector,
            admitter,
            audit,
            clock,
            changes: Arc::new(tokio::sync::Mutex::new(())),
            worker: Arc::new(StdMutex::new(WorkerState {
                active_id: None,
                next_id: 0,
                wake_epoch: 0,
                stream_state: HooksStreamState::Idle,
                task: None,
            })),
            wake: Arc::new(Notify::new()),
            backoff_initial,
            target_resolver: StdMutex::new(None),
        });
        let watcher: Weak<dyn CloudConnectionWatcher> =
            Arc::downgrade(&service) as Weak<dyn CloudConnectionWatcher>;
        connections_for_watcher.add_watcher(watcher);
        service
    }

    pub fn set_target_resolver(&self, resolver: Arc<dyn WebhookTargetResolver>) {
        *self
            .target_resolver
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(resolver);
    }

    pub fn stream_state(&self) -> HooksStreamState {
        lock_worker(&self.worker).stream_state
    }

    pub async fn list_hooks(self: &Arc<Self>) -> Result<HooksListView, WebhooksError> {
        let _guard = self.changes.lock().await;
        let Some(generation) = self.access.generation() else {
            self.stop_worker();
            return Ok(HooksListView::Locked);
        };
        let connection = match self.connections.current_connection().await {
            Ok(Some((gen_checked, conn))) if gen_checked == generation => conn,
            Ok(Some(_)) | Err(CloudError::VaultLocked) => {
                self.stop_worker();
                return Ok(HooksListView::Locked);
            }
            Ok(None) => {
                self.stop_worker();
                return Ok(HooksListView::Disconnected);
            }
            Err(_) => return Err(WebhooksError::StorageUnavailable),
        };
        if self.access.generation() != Some(generation) {
            self.stop_worker();
            return Ok(HooksListView::Locked);
        }
        let owner = ActiveHooksOwner::from_connection(generation, &connection);
        let state = self.load_aligned_state(&owner).await?;
        if state.hooks.is_empty() {
            self.stop_worker();
        } else {
            self.ensure_worker_running();
        }
        Ok(HooksListView::Connected {
            stream_state: self.stream_state(),
            hooks: state.hooks,
        })
    }

    pub async fn create_hook(
        self: &Arc<Self>,
        caller: CloudCaller,
        label_raw: String,
        provider: HookProvider,
        conversation_id: String,
    ) -> Result<CreatedHookView, WebhooksError> {
        let label = HookLabel::new(label_raw).map_err(|_| WebhooksError::InvalidRequest)?;
        let generation = self.access.generation().ok_or(WebhooksError::VaultLocked)?;
        let _guard = self.changes.lock().await;
        if self.access.generation() != Some(generation) {
            return Err(WebhooksError::VaultLocked);
        }

        let connection = self.active_connection_in(generation).await?;
        let owner = ActiveHooksOwner::from_connection(generation, &connection);
        let now_seconds = (self.clock.unix_milliseconds() / 1000).max(1);
        if connection.account().expires_at_seconds() <= now_seconds {
            return Err(WebhooksError::TokenExpired);
        }

        let mut current_state = self.load_aligned_state(&owner).await?;
        if current_state.hooks.len() >= MAX_CLOUD_HOOKS {
            return Err(WebhooksError::HookLimitReached);
        }

        let operation_id = random_id(16).map_err(|()| WebhooksError::StorageUnavailable)?;
        self.audit
            .record(&CloudAuditRecord {
                operation_id: operation_id.clone(),
                caller: caller.clone(),
                event: CloudAuditEvent::HookCreateRequested {
                    provider,
                    conversation_id: conversation_id.clone(),
                },
            })
            .await
            .map_err(|_| WebhooksError::AuditUnavailable)?;

        if let Err(err) = self.verify_same_owner(&owner).await {
            let cause = if err == WebhooksError::VaultLocked {
                "vault_locked"
            } else {
                "not_connected"
            };
            self.audit_create_failed(&operation_id, &caller, provider, &conversation_id, cause)
                .await;
            return Err(err);
        }

        let keys = match self.ensure_inbox_keys(generation, now_seconds).await {
            Ok(keys) => keys,
            Err(err) => {
                self.audit_create_failed(
                    &operation_id,
                    &caller,
                    provider,
                    &conversation_id,
                    "keys_unavailable",
                )
                .await;
                return Err(err);
            }
        };

        let signing_secret = match self.crypto.generate_signing_secret() {
            Ok(secret) => secret,
            Err(_) => {
                self.audit_create_failed(
                    &operation_id,
                    &caller,
                    provider,
                    &conversation_id,
                    "entropy_unavailable",
                )
                .await;
                return Err(WebhooksError::StorageUnavailable);
            }
        };

        let remote = match self
            .control
            .register_hook(
                connection.hooks_url(),
                &keys.current().public_key_hex(),
                connection.admission_token(),
                provider.required_signature_header(),
            )
            .await
        {
            Ok(registered) => registered,
            Err(control_err) => {
                let mapped = map_control_error(control_err);
                self.audit_create_failed(
                    &operation_id,
                    &caller,
                    provider,
                    &conversation_id,
                    control_error_slug(control_err),
                )
                .await;
                return Err(mapped);
            }
        };

        if let Err(err) = self.verify_same_owner(&owner).await {
            let _ = self
                .control
                .revoke_hook(connection.hooks_url(), &remote.hook_id)
                .await;
            let cause = if err == WebhooksError::VaultLocked {
                "vault_locked"
            } else {
                "not_connected"
            };
            self.audit_create_failed(&operation_id, &caller, provider, &conversation_id, cause)
                .await;
            return Err(err);
        }

        let creator = HookCreator {
            organization_id: caller.organization_id.clone(),
            principal_id: caller.principal_id.clone(),
            credential_id: caller.credential_id.clone(),
        };
        let record = match HookRecord::new(
            remote.hook_id.clone(),
            label,
            provider,
            conversation_id.clone(),
            remote.url,
            signing_secret.clone(),
            creator,
            now_seconds,
            None,
            0,
            TurnBudget::empty(),
        ) {
            Ok(record) => record,
            Err(problem) => {
                let _ = self
                    .control
                    .revoke_hook(connection.hooks_url(), &remote.hook_id)
                    .await;
                self.audit_create_failed(
                    &operation_id,
                    &caller,
                    provider,
                    &conversation_id,
                    "invalid_remote_hook",
                )
                .await;
                return Err(map_hook_problem(problem));
            }
        };

        let prior_state = current_state.clone();
        current_state.align_to_owner(&owner.user_id, &owner.hooks_url);
        if let Err(problem) = current_state.add_hook(record.clone()) {
            let _ = self
                .control
                .revoke_hook(connection.hooks_url(), &remote.hook_id)
                .await;
            self.audit_create_failed(
                &operation_id,
                &caller,
                provider,
                &conversation_id,
                "hook_limit",
            )
            .await;
            return Err(map_hook_problem(problem));
        }

        if let Err(store_err) = self.store.save_state(generation, &current_state).await {
            let _ = self
                .control
                .revoke_hook(connection.hooks_url(), &remote.hook_id)
                .await;
            self.audit_create_failed(
                &operation_id,
                &caller,
                provider,
                &conversation_id,
                "store_failed",
            )
            .await;
            return Err(map_store_error(store_err));
        }

        if self
            .audit
            .record(&CloudAuditRecord {
                operation_id,
                caller,
                event: CloudAuditEvent::HookCreated {
                    hook_id: remote.hook_id.as_str().to_owned(),
                    provider,
                    conversation_id,
                },
            })
            .await
            .is_err()
        {
            let _ = self.store.save_state(generation, &prior_state).await;
            let _ = self
                .control
                .revoke_hook(connection.hooks_url(), &remote.hook_id)
                .await;
            return Err(WebhooksError::AuditUnavailable);
        }

        self.ensure_worker_running();
        Ok(CreatedHookView {
            signing_secret_hex: signing_secret.to_hex(),
            signature_header: provider.required_signature_header(),
            hook: record,
        })
    }

    pub async fn revoke_hook(
        self: &Arc<Self>,
        caller: CloudCaller,
        hook_id_raw: String,
    ) -> Result<HooksListView, WebhooksError> {
        let hook_id = HookId::new(hook_id_raw).map_err(|_| WebhooksError::InvalidRequest)?;
        let generation = self.access.generation().ok_or(WebhooksError::VaultLocked)?;
        let _guard = self.changes.lock().await;
        if self.access.generation() != Some(generation) {
            return Err(WebhooksError::VaultLocked);
        }

        let connection = self.active_connection_in(generation).await?;
        let owner = ActiveHooksOwner::from_connection(generation, &connection);
        let mut current_state = self.load_aligned_state(&owner).await?;
        if current_state.hook(hook_id.as_str()).is_none() {
            return Err(WebhooksError::HookNotFound);
        }

        let operation_id = random_id(16).map_err(|()| WebhooksError::StorageUnavailable)?;
        self.audit
            .record(&CloudAuditRecord {
                operation_id: operation_id.clone(),
                caller: caller.clone(),
                event: CloudAuditEvent::HookRevokeRequested {
                    hook_id: hook_id.as_str().to_owned(),
                },
            })
            .await
            .map_err(|_| WebhooksError::AuditUnavailable)?;

        if let Err(err) = self.verify_same_owner(&owner).await {
            let cause = if err == WebhooksError::VaultLocked {
                "vault_locked"
            } else {
                "not_connected"
            };
            let _ = self
                .audit
                .record(&CloudAuditRecord {
                    operation_id,
                    caller,
                    event: CloudAuditEvent::HookRevokeFailed {
                        hook_id: hook_id.as_str().to_owned(),
                        cause,
                    },
                })
                .await;
            return Err(err);
        }

        if let Err(control_err) = self
            .control
            .revoke_hook(connection.hooks_url(), &hook_id)
            .await
        {
            let _ = self
                .audit
                .record(&CloudAuditRecord {
                    operation_id,
                    caller,
                    event: CloudAuditEvent::HookRevokeFailed {
                        hook_id: hook_id.as_str().to_owned(),
                        cause: control_error_slug(control_err),
                    },
                })
                .await;
            return Err(map_control_error(control_err));
        }

        if let Err(err) = self.verify_same_owner(&owner).await {
            let cause = if err == WebhooksError::VaultLocked {
                "vault_locked"
            } else {
                "not_connected"
            };
            let _ = self
                .audit
                .record(&CloudAuditRecord {
                    operation_id,
                    caller,
                    event: CloudAuditEvent::HookRevokeFailed {
                        hook_id: hook_id.as_str().to_owned(),
                        cause,
                    },
                })
                .await;
            return Err(err);
        }

        current_state.align_to_owner(&owner.user_id, &owner.hooks_url);
        current_state.remove_hook(&hook_id);
        if let Err(store_err) = self.store.save_state(generation, &current_state).await {
            let _ = self
                .audit
                .record(&CloudAuditRecord {
                    operation_id,
                    caller,
                    event: CloudAuditEvent::HookRevokeFailed {
                        hook_id: hook_id.as_str().to_owned(),
                        cause: "store_failed",
                    },
                })
                .await;
            return Err(map_store_error(store_err));
        }

        if current_state.hooks.is_empty() {
            self.stop_worker();
        }

        if self
            .audit
            .record(&CloudAuditRecord {
                operation_id,
                caller,
                event: CloudAuditEvent::HookRevoked {
                    hook_id: hook_id.as_str().to_owned(),
                },
            })
            .await
            .is_err()
        {
            return Err(WebhooksError::AuditUnavailable);
        }

        Ok(HooksListView::Connected {
            stream_state: self.stream_state(),
            hooks: current_state.hooks,
        })
    }

    pub async fn quota(&self) -> Result<QuotaSummary, WebhooksError> {
        let generation = self.access.generation().ok_or(WebhooksError::VaultLocked)?;
        let connection = self.active_connection_in(generation).await?;
        let owner = ActiveHooksOwner::from_connection(generation, &connection);
        let result = self.control.fetch_quota(connection.hooks_url()).await;
        self.verify_same_owner(&owner).await?;
        match result {
            Ok(Some(summary)) => Ok(summary),
            Ok(None) => Ok(QuotaSummary::default_for_tier(connection.account().tier())),
            Err(err) => Err(map_control_error(err)),
        }
    }

    pub async fn dead_letters(&self) -> Result<Vec<DeadLetterEntry>, WebhooksError> {
        let generation = self.access.generation().ok_or(WebhooksError::VaultLocked)?;
        let _guard = self.changes.lock().await;
        if self.access.generation() != Some(generation) {
            return Err(WebhooksError::VaultLocked);
        }
        let connection = self.active_connection_in(generation).await?;
        let owner = ActiveHooksOwner::from_connection(generation, &connection);
        let state = self.load_aligned_state(&owner).await?;
        Ok(state.dead_letters)
    }

    pub async fn dismiss_dead_letter(
        &self,
        id: String,
    ) -> Result<Vec<DeadLetterEntry>, WebhooksError> {
        if id.is_empty() || id.chars().any(char::is_control) {
            return Err(WebhooksError::InvalidRequest);
        }
        let generation = self.access.generation().ok_or(WebhooksError::VaultLocked)?;
        let _guard = self.changes.lock().await;
        if self.access.generation() != Some(generation) {
            return Err(WebhooksError::VaultLocked);
        }
        let connection = self.active_connection_in(generation).await?;
        let owner = ActiveHooksOwner::from_connection(generation, &connection);
        let mut state = self.load_aligned_state(&owner).await?;
        if !state.dismiss_dead_letter(&id) {
            return Err(WebhooksError::DeadLetterNotFound);
        }
        state.align_to_owner(&owner.user_id, &owner.hooks_url);
        self.store
            .save_state(generation, &state)
            .await
            .map_err(map_store_error)?;
        Ok(state.dead_letters)
    }

    pub fn stop_worker(&self) {
        let mut guard = lock_worker(&self.worker);
        guard.active_id = None;
        if let Some(handle) = guard.task.take() {
            handle.abort();
        }
        guard.stream_state = HooksStreamState::Idle;
    }

    pub fn ensure_worker_running(self: &Arc<Self>) {
        let mut guard = lock_worker(&self.worker);
        guard.wake_epoch = guard.wake_epoch.wrapping_add(1);
        if guard.active_id.is_some() {
            if let Some(ref handle) = guard.task {
                if !handle.is_finished() {
                    self.wake.notify_one();
                    return;
                }
            }
        }
        guard.next_id = guard.next_id.wrapping_add(1);
        let worker_id = guard.next_id;
        guard.active_id = Some(worker_id);
        guard.stream_state = HooksStreamState::Connecting;
        let this = Arc::clone(self);
        let joined = tokio::spawn(async move {
            this.run_stream_supervisor(worker_id).await;
        });
        guard.task = Some(joined.abort_handle());
    }

    fn snapshot_wake_epoch(&self, worker_id: u64) -> Option<u64> {
        let guard = lock_worker(&self.worker);
        if guard.active_id == Some(worker_id) {
            Some(guard.wake_epoch)
        } else {
            None
        }
    }

    fn try_retire_idle(&self, worker_id: u64, checked_epoch: u64) -> bool {
        let mut guard = lock_worker(&self.worker);
        if guard.active_id != Some(worker_id) {
            return true;
        }
        if guard.wake_epoch != checked_epoch {
            return false;
        }
        guard.active_id = None;
        guard.stream_state = HooksStreamState::Idle;
        guard.task = None;
        true
    }

    fn set_owned_worker_state(&self, worker_id: u64, next: HooksStreamState) {
        let mut guard = lock_worker(&self.worker);
        if guard.active_id == Some(worker_id) {
            guard.stream_state = next;
        }
    }

    async fn verify_same_owner(
        &self,
        expected: &ActiveHooksOwner,
    ) -> Result<VerifiedCloudConnection, WebhooksError> {
        if self.access.generation() != Some(expected.generation) {
            return Err(WebhooksError::VaultLocked);
        }
        let connection = self.active_connection_in(expected.generation).await?;
        if connection.account().user_id() != expected.user_id
            || connection.hooks_url() != expected.hooks_url
        {
            return Err(WebhooksError::NotConnected);
        }
        Ok(connection)
    }

    async fn load_aligned_state(
        &self,
        owner: &ActiveHooksOwner,
    ) -> Result<HooksStateSnapshot, WebhooksError> {
        let mut state = self
            .store
            .load_state(owner.generation)
            .await
            .map_err(map_store_error)?;
        let mismatched = !state.matches_owner(&owner.user_id, &owner.hooks_url);
        if mismatched {
            state.align_to_owner(&owner.user_id, &owner.hooks_url);
            self.store
                .save_state(owner.generation, &state)
                .await
                .map_err(map_store_error)?;
        }
        Ok(state)
    }

    async fn active_connection_in(
        &self,
        generation: u64,
    ) -> Result<VerifiedCloudConnection, WebhooksError> {
        match self.connections.current_connection().await {
            Ok(Some((gen_checked, connection))) if gen_checked == generation => Ok(connection),
            Ok(Some(_)) | Err(CloudError::VaultLocked) => Err(WebhooksError::VaultLocked),
            Ok(None) => Err(WebhooksError::NotConnected),
            Err(_) => Err(WebhooksError::StorageUnavailable),
        }
    }

    async fn ensure_inbox_keys(
        &self,
        generation: u64,
        now_seconds: u64,
    ) -> Result<InboxKeyRing, WebhooksError> {
        let loaded = self
            .store
            .load_keys(generation)
            .await
            .map_err(map_store_error)?;
        match loaded {
            Some(existing) if !existing.current().needs_rotation(now_seconds) => Ok(existing),
            Some(existing) => {
                let next = self
                    .crypto
                    .generate_inbox_keypair(now_seconds)
                    .map_err(|_| WebhooksError::StorageUnavailable)?;
                let rotated = existing.rotate(next);
                self.store
                    .save_keys(generation, &rotated)
                    .await
                    .map_err(map_store_error)?;
                Ok(rotated)
            }
            None => {
                let fresh = self
                    .crypto
                    .generate_inbox_keypair(now_seconds)
                    .map_err(|_| WebhooksError::StorageUnavailable)?;
                let ring = InboxKeyRing::new(fresh, None);
                self.store
                    .save_keys(generation, &ring)
                    .await
                    .map_err(map_store_error)?;
                Ok(ring)
            }
        }
    }

    async fn audit_create_failed(
        &self,
        operation_id: &str,
        caller: &CloudCaller,
        provider: HookProvider,
        conversation_id: &str,
        cause: &'static str,
    ) {
        let _ = self
            .audit
            .record(&CloudAuditRecord {
                operation_id: operation_id.to_owned(),
                caller: caller.clone(),
                event: CloudAuditEvent::HookCreateFailed {
                    provider,
                    conversation_id: conversation_id.to_owned(),
                    cause,
                },
            })
            .await;
    }

    async fn run_stream_supervisor(self: Arc<Self>, worker_id: u64) {
        let mut backoff = self.backoff_initial;
        loop {
            let Some(checked_epoch) = self.snapshot_wake_epoch(worker_id) else {
                return;
            };
            let Some((active_owner, connection, after_seq)) = self.stream_prerequisite().await
            else {
                if self.try_retire_idle(worker_id, checked_epoch) {
                    return;
                }
                continue;
            };

            self.set_owned_worker_state(worker_id, HooksStreamState::Connecting);
            let connect_attempt = tokio::select! {
                outcome = self.connector.connect(connection.hooks_url(), after_seq) => Some(outcome),
                () = self.wake.notified() => None,
            };
            let mut stream = match connect_attempt {
                None => continue,
                Some(Ok(stream)) => {
                    let Some(post_connect_epoch) = self.snapshot_wake_epoch(worker_id) else {
                        return;
                    };
                    match self.stream_prerequisite().await {
                        Some((now_owner, _, _)) if now_owner == active_owner => {}
                        Some(_) => {
                            backoff = self.backoff_initial;
                            continue;
                        }
                        None => {
                            if self.try_retire_idle(worker_id, post_connect_epoch) {
                                return;
                            }
                            continue;
                        }
                    }
                    backoff = self.backoff_initial;
                    self.set_owned_worker_state(worker_id, HooksStreamState::Live);
                    stream
                }
                Some(Err(_)) => {
                    let Some(err_epoch) = self.snapshot_wake_epoch(worker_id) else {
                        return;
                    };
                    if self.stream_prerequisite().await.is_none() {
                        if self.try_retire_idle(worker_id, err_epoch) {
                            return;
                        }
                        continue;
                    }
                    self.set_owned_worker_state(worker_id, HooksStreamState::Reconnecting);
                    tokio::select! {
                        () = nessa_timer::clock::sleep(backoff) => {}
                        () = self.wake.notified() => {}
                    }
                    backoff = (backoff * 2).min(MAX_BACKOFF);
                    continue;
                }
            };

            let mut acked_window = BTreeSet::new();
            let mut wake_drained = 0usize;
            loop {
                if self.snapshot_wake_epoch(worker_id).is_none()
                    || self.access.generation() != Some(active_owner.generation)
                {
                    break;
                }
                let delivery = tokio::select! {
                    item = stream.next_delivery() => match item {
                        Ok(delivery) => delivery,
                        Err(_) => break,
                    },
                    () = self.wake.notified() => {
                        let Some(wake_epoch) = self.snapshot_wake_epoch(worker_id) else {
                            return;
                        };
                        match self.stream_prerequisite().await {
                            None => {
                                if self.try_retire_idle(worker_id, wake_epoch) {
                                    return;
                                }
                                break;
                            }
                            Some((now_owner, _, _)) if now_owner != active_owner => {
                                backoff = self.backoff_initial;
                                break;
                            }
                            Some(_) => continue,
                        }
                    }
                };

                let outcome = self
                    .process_one_delivery(&active_owner, delivery, &mut acked_window)
                    .await;
                match outcome {
                    DeliveryDisposition::Ack(seq) => {
                        if stream.ack_sequences(&[seq]).await.is_err() {
                            break;
                        }
                        wake_drained += 1;
                        if wake_drained >= HOOK_MAX_WAKE_DRAIN {
                            wake_drained = 0;
                            nessa_timer::clock::sleep(WAKE_DRAIN_PAUSE).await;
                        }
                    }
                    DeliveryDisposition::TransientPause => {
                        break;
                    }
                }
            }

            let Some(end_epoch) = self.snapshot_wake_epoch(worker_id) else {
                return;
            };
            match self.stream_prerequisite().await {
                None => {
                    if self.try_retire_idle(worker_id, end_epoch) {
                        return;
                    }
                    continue;
                }
                Some((now_owner, _, _)) if now_owner != active_owner => {
                    backoff = self.backoff_initial;
                    continue;
                }
                Some(_) => {}
            }
            self.set_owned_worker_state(worker_id, HooksStreamState::Reconnecting);
            tokio::select! {
                () = nessa_timer::clock::sleep(backoff) => {}
                () = self.wake.notified() => {}
            }
            backoff = (backoff * 2).min(MAX_BACKOFF);
        }
    }

    async fn stream_prerequisite(
        &self,
    ) -> Option<(ActiveHooksOwner, VerifiedCloudConnection, u64)> {
        let generation = self.access.generation()?;
        let (conn_gen, connection) = self.connections.current_connection().await.ok()??;
        if conn_gen != generation {
            return None;
        }
        let owner = ActiveHooksOwner::from_connection(generation, &connection);
        let state = self.store.load_state(generation).await.ok()?;
        if !state.matches_owner(&owner.user_id, &owner.hooks_url) || state.hooks.is_empty() {
            return None;
        }
        Some((owner, connection, state.after_seq))
    }

    async fn process_one_delivery(
        &self,
        expected_owner: &ActiveHooksOwner,
        delivery: SealedInboxDelivery,
        acked_window: &mut BTreeSet<u64>,
    ) -> DeliveryDisposition {
        let _guard = self.changes.lock().await;
        let Ok(connection) = self.verify_same_owner(expected_owner).await else {
            return DeliveryDisposition::TransientPause;
        };
        let generation = expected_owner.generation;
        let Ok(mut state) = self.store.load_state(generation).await else {
            return DeliveryDisposition::TransientPause;
        };
        if !state.matches_owner(&expected_owner.user_id, &expected_owner.hooks_url) {
            return DeliveryDisposition::TransientPause;
        }
        if delivery.seq <= state.after_seq || acked_window.contains(&delivery.seq) {
            return DeliveryDisposition::Ack(delivery.seq);
        }

        let keys = match self.store.load_keys(generation).await {
            Ok(Some(keys)) => keys,
            Ok(None) => {
                return self
                    .record_dead_letter(
                        expected_owner,
                        &mut state,
                        acked_window,
                        &delivery,
                        DeadLetterReason::UnknownKey,
                    )
                    .await;
            }
            Err(StoreError::Locked | StoreError::Unavailable) => {
                return DeliveryDisposition::TransientPause;
            }
        };

        if state.hook(&delivery.hook_id).is_none() {
            return self
                .record_dead_letter(
                    expected_owner,
                    &mut state,
                    acked_window,
                    &delivery,
                    DeadLetterReason::UnknownHook,
                )
                .await;
        }

        let decrypted = match self
            .crypto
            .open_envelope(&keys, connection.gateway_key(), &delivery)
        {
            Ok(request) => request,
            Err(EnvelopeOpenError::UnknownKey) => {
                return self
                    .record_dead_letter(
                        expected_owner,
                        &mut state,
                        acked_window,
                        &delivery,
                        DeadLetterReason::UnknownKey,
                    )
                    .await;
            }
            Err(EnvelopeOpenError::DecryptionFailed) => {
                return self
                    .record_dead_letter(
                        expected_owner,
                        &mut state,
                        acked_window,
                        &delivery,
                        DeadLetterReason::DecryptionFailed,
                    )
                    .await;
            }
            Err(EnvelopeOpenError::InvalidEnvelope) => {
                return self
                    .record_dead_letter(
                        expected_owner,
                        &mut state,
                        acked_window,
                        &delivery,
                        DeadLetterReason::InvalidEnvelope,
                    )
                    .await;
            }
        };

        let (hook_id, provider, secret, creator, conversation_id) = {
            let Some(hook) = state.hook(&delivery.hook_id) else {
                return self
                    .record_dead_letter(
                        expected_owner,
                        &mut state,
                        acked_window,
                        &delivery,
                        DeadLetterReason::UnknownHook,
                    )
                    .await;
            };
            (
                hook.hook_id().clone(),
                hook.provider(),
                hook.signing_secret().clone(),
                hook.creator().clone(),
                hook.conversation_id().to_owned(),
            )
        };

        let extracted = match self.crypto.verify_and_extract(
            provider,
            &secret,
            &hook_id,
            delivery.seq,
            delivery.received_at_seconds,
            &decrypted,
        ) {
            Ok(turn) => turn,
            Err(problem) => {
                return self
                    .record_dead_letter(
                        expected_owner,
                        &mut state,
                        acked_window,
                        &delivery,
                        problem.into_reason(),
                    )
                    .await;
            }
        };

        let now_seconds = (self.clock.unix_milliseconds() / 1000).max(1);
        let budget_ok = state
            .hook_mut(&delivery.hook_id)
            .is_some_and(|hook| hook.try_consume_turn_budget(now_seconds));
        if !budget_ok {
            return self
                .record_dead_letter(
                    expected_owner,
                    &mut state,
                    acked_window,
                    &delivery,
                    DeadLetterReason::BudgetExceeded,
                )
                .await;
        }

        let resolver = self
            .target_resolver
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone();
        let routed_conversation_id =
            if matches!(provider, HookProvider::Github | HookProvider::GithubApp)
                && !extracted.github_refs.is_empty()
            {
                match resolver {
                    Some(ref r) => {
                        r.resolve_github_conversation(&creator, &extracted.github_refs)
                            .await
                    }
                    None => None,
                }
            } else {
                None
            };

        let primary_target = routed_conversation_id
            .as_deref()
            .unwrap_or(conversation_id.as_str());
        let (admitted_conversation_id, admission_result) = match self
            .admitter
            .admit_turn(
                &hook_id,
                &creator,
                primary_target,
                &extracted.event_id,
                extracted.formatted_text.clone(),
            )
            .await
        {
            Err(TurnAdmissionError::ConversationUnavailable)
                if routed_conversation_id.is_some()
                    && primary_target != conversation_id.as_str() =>
            {
                let fallback = self
                    .admitter
                    .admit_turn(
                        &hook_id,
                        &creator,
                        &conversation_id,
                        &extracted.event_id,
                        extracted.formatted_text,
                    )
                    .await;
                (conversation_id.clone(), fallback)
            }
            other => (primary_target.to_owned(), other),
        };

        let execution_id = match admission_result {
            Ok(execution_id) => execution_id,
            Err(TurnAdmissionError::UnauthorizedCreator) => {
                if self.verify_same_owner(expected_owner).await.is_err() {
                    return DeliveryDisposition::TransientPause;
                }
                return self
                    .record_dead_letter(
                        expected_owner,
                        &mut state,
                        acked_window,
                        &delivery,
                        DeadLetterReason::UnauthorizedCreator,
                    )
                    .await;
            }
            Err(TurnAdmissionError::ConversationUnavailable) => {
                if self.verify_same_owner(expected_owner).await.is_err() {
                    return DeliveryDisposition::TransientPause;
                }
                return self
                    .record_dead_letter(
                        expected_owner,
                        &mut state,
                        acked_window,
                        &delivery,
                        DeadLetterReason::ConversationUnavailable,
                    )
                    .await;
            }
            Err(TurnAdmissionError::TransientUnavailable) => {
                return DeliveryDisposition::TransientPause;
            }
        };

        if self.verify_same_owner(expected_owner).await.is_err() {
            return DeliveryDisposition::TransientPause;
        }

        if self
            .audit
            .record(&CloudAuditRecord {
                operation_id: format!("delivery-{}-{}", hook_id.as_str(), delivery.seq),
                caller: CloudCaller {
                    organization_id: creator.organization_id,
                    principal_id: creator.principal_id,
                    credential_id: creator.credential_id,
                },
                event: CloudAuditEvent::HookDeliveryAdmitted {
                    hook_id: hook_id.as_str().to_owned(),
                    conversation_id: admitted_conversation_id,
                    seq: delivery.seq,
                    execution_id,
                },
            })
            .await
            .is_err()
        {
            return DeliveryDisposition::TransientPause;
        }

        state.align_to_owner(&expected_owner.user_id, &expected_owner.hooks_url);
        if let Some(hook) = state.hook_mut(&delivery.hook_id) {
            hook.record_delivered(now_seconds);
        }
        advance_contiguous_cursor(&mut state, acked_window, delivery.seq);
        if self.store.save_state(generation, &state).await.is_err() {
            return DeliveryDisposition::TransientPause;
        }

        DeliveryDisposition::Ack(delivery.seq)
    }

    async fn record_dead_letter(
        &self,
        expected_owner: &ActiveHooksOwner,
        state: &mut HooksStateSnapshot,
        acked_window: &mut BTreeSet<u64>,
        delivery: &SealedInboxDelivery,
        reason: DeadLetterReason,
    ) -> DeliveryDisposition {
        let (hook_label, provider, caller) = match state.hook(&delivery.hook_id) {
            Some(hook) => (
                Some(hook.label().as_str().to_owned()),
                Some(hook.provider()),
                CloudCaller {
                    organization_id: hook.creator().organization_id.clone(),
                    principal_id: hook.creator().principal_id.clone(),
                    credential_id: hook.creator().credential_id.clone(),
                },
            ),
            None => (
                None,
                None,
                CloudCaller {
                    organization_id: "local".to_owned(),
                    principal_id: "nessa-cloud-inbox".to_owned(),
                    credential_id: "nessa-cloud-inbox".to_owned(),
                },
            ),
        };
        let safe_seq = delivery.seq.clamp(1, MAX_EXPIRES_AT_SECONDS);
        let safe_received_at = delivery.received_at_seconds.min(MAX_EXPIRES_AT_SECONDS);
        let entry_id = format!("dl_{safe_seq}");
        let safe_hook_id = HookId::new(delivery.hook_id.clone())
            .map(|id| id.as_str().to_owned())
            .unwrap_or_else(|_| "whk_invalid".to_owned());
        if self
            .audit
            .record(&CloudAuditRecord {
                operation_id: format!("deadletter-{safe_hook_id}-{safe_seq}"),
                caller,
                event: CloudAuditEvent::HookDeliveryDeadLettered {
                    hook_id: safe_hook_id.clone(),
                    seq: safe_seq,
                    reason,
                },
            })
            .await
            .is_err()
        {
            return DeliveryDisposition::TransientPause;
        }
        if let Ok(entry) = DeadLetterEntry::new(
            entry_id,
            safe_hook_id,
            hook_label,
            provider,
            safe_seq,
            safe_received_at,
            reason,
        ) {
            state.push_dead_letter(entry);
        }
        state.align_to_owner(&expected_owner.user_id, &expected_owner.hooks_url);
        advance_contiguous_cursor(state, acked_window, delivery.seq);
        if self
            .store
            .save_state(expected_owner.generation, state)
            .await
            .is_err()
        {
            return DeliveryDisposition::TransientPause;
        }
        DeliveryDisposition::Ack(delivery.seq)
    }
}

impl CloudConnectionWatcher for NessaCloudWebhooks {
    fn connection_changed(&self) {
        self.wake.notify_one();
        if let Some(this) = self.self_weak.upgrade() {
            if let Ok(handle) = tokio::runtime::Handle::try_current() {
                handle.spawn(nessa_telemetry::Run::here().carry(async move {
                    let _ = this.list_hooks().await;
                }));
            }
        }
    }
}

enum DeliveryDisposition {
    Ack(u64),
    TransientPause,
}

fn advance_contiguous_cursor(
    state: &mut HooksStateSnapshot,
    acked_window: &mut BTreeSet<u64>,
    seq: u64,
) {
    if seq <= state.after_seq {
        return;
    }
    acked_window.insert(seq);
    while let Some(next) = state.after_seq.checked_add(1) {
        if acked_window.remove(&next) {
            state.after_seq = next;
        } else {
            break;
        }
    }
    while acked_window.len() > 512 {
        let Some(&lowest) = acked_window.iter().next() else {
            break;
        };
        acked_window.remove(&lowest);
        if lowest > state.after_seq {
            state.after_seq = lowest;
        }
        while let Some(next) = state.after_seq.checked_add(1) {
            if acked_window.remove(&next) {
                state.after_seq = next;
            } else {
                break;
            }
        }
    }
}

fn map_store_error(error: StoreError) -> WebhooksError {
    match error {
        StoreError::Locked => WebhooksError::VaultLocked,
        StoreError::Unavailable => WebhooksError::StorageUnavailable,
    }
}

fn map_control_error(error: ControlPlaneError) -> WebhooksError {
    match error {
        ControlPlaneError::QuotaExceeded => WebhooksError::QuotaExceeded,
        ControlPlaneError::TokenRejected => WebhooksError::TokenExpired,
        ControlPlaneError::InvalidResponse | ControlPlaneError::UpstreamUnavailable => {
            WebhooksError::UpstreamUnavailable
        }
    }
}

fn control_error_slug(error: ControlPlaneError) -> &'static str {
    match error {
        ControlPlaneError::QuotaExceeded => "quota_exceeded",
        ControlPlaneError::TokenRejected => "token_rejected",
        ControlPlaneError::InvalidResponse => "invalid_response",
        ControlPlaneError::UpstreamUnavailable => "upstream_unavailable",
    }
}

fn map_hook_problem(problem: HookProblem) -> WebhooksError {
    match problem {
        HookProblem::LimitReached => WebhooksError::HookLimitReached,
        _ => WebhooksError::InvalidRequest,
    }
}

fn lock_worker(mutex: &StdMutex<WorkerState>) -> std::sync::MutexGuard<'_, WorkerState> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn random_id(byte_len: usize) -> Result<String, ()> {
    let mut buffer = Zeroizing::new(vec![0u8; byte_len]);
    getrandom::fill(&mut buffer).map_err(|_| ())?;
    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(buffer.as_slice()))
}
