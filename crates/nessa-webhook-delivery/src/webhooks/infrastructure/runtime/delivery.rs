use super::WebhookRuntime;
use crate::webhooks::application::{
    AdmissionFailure, AdmitDelivery, DispatchAdmission, ReadWebhookRecords, WebhookReadFailure,
};
use nessa_auth_ports::{
    application::credential_admin::CredentialAdminError,
    domain::{CredentialId, Resource},
};
use nessa_contract_desk::shapes::{WebhookPendingOutcome, WebhookRefusal};
use nessa_contract_sessions::limits::{MAX_RECORD_PAGE_PAYLOAD_BYTES, MAX_RECORD_PAGE_RECORDS};
use nessa_conversation::application::{
    ConversationAccessPolicyEvaluator, ConversationError, ConversationRepository,
    PrincipalRecordReadSource, RecordReadError, RecordReadOperation, RecordReadValue, ShareGrants,
};
use nessa_product_values::limits::MAX_PHYSICAL_RECORD_PAYLOAD_BYTES;
use nessa_session_view::domain::ConversationId;
use nessa_sync::replication::domain::{Limits, PageRequest};
use nessa_timer::clock;
use nessa_timer::clock::Instant;
use nessa_webhooks::application::{
    ExpiryObserver, ObserveRegistrationStop, Outbox, OutboxError, QueueInitiator, QueuedRecord,
    Registration, StopFailure, StopObservationResult, Target, WebhookHttp, MAX_CURSORS,
    MAX_OUTBOX_WORKERS,
};
use nessa_webhooks::domain::{Delivery, Observation};
use nessa_webhooks::infrastructure::record_message;
use nessa_webhooks::infrastructure::DeliveryAttempt;
use serde::Deserialize;
use serde_json::value::RawValue;
#[cfg(any(test, feature = "test-support"))]
use std::sync::atomic::Ordering;
use std::{
    collections::HashSet,
    sync::{Arc, PoisonError},
    time::Duration,
};
use tokio::sync::Semaphore;
use uuid::Uuid;

const INITIAL_BACKOFF_MS: u64 = 1_000;
const MAX_BACKOFF_MS: u64 = 60_000;

#[derive(Clone, Copy, Debug)]
pub(super) struct RegistrationBackoff {
    failures: u32,
    next_at_ms: u64,
}

#[derive(Clone)]
pub struct DeliveryDependencies {
    pub grants: Arc<dyn ShareGrants>,
    pub conversations: Arc<dyn ConversationRepository>,
    pub source: Arc<dyn PrincipalRecordReadSource>,
    pub policy: Arc<dyn ConversationAccessPolicyEvaluator>,
    pub capacity: Arc<Semaphore>,
    pub gateway: Resource,
    pub http: Arc<dyn WebhookHttp>,
}
#[derive(Clone)]
pub(super) struct PendingSettlement {
    attempt: DeliveryAttempt,
    before: Delivery,
    outcome: PendingOutcome,
    at_ms: Option<u64>,
}
impl PendingSettlement {
    pub(super) fn status(&self) -> WebhookPendingOutcome {
        match self.outcome {
            PendingOutcome::Response(_) => WebhookPendingOutcome::Response,
            PendingOutcome::Unposted { .. } => WebhookPendingOutcome::Unposted,
        }
    }
}
#[derive(Clone)]
enum PendingOutcome {
    Response(Observation),
    Unposted { sending: Delivery, expired: bool },
}
#[derive(Debug)]
enum CycleFailure {
    Retry,
    Fatal,
}
impl From<CredentialAdminError> for CycleFailure {
    fn from(_: CredentialAdminError) -> Self {
        Self::Fatal
    }
}
fn store_failure(error: OutboxError) -> CycleFailure {
    match error {
        OutboxError::Unavailable | OutboxError::Capacity | OutboxError::Conflict => {
            CycleFailure::Retry
        }
        OutboxError::Invalid | OutboxError::ResetRequired => CycleFailure::Fatal,
    }
}
#[derive(Deserialize)]
struct EncodedPage {
    payload: EncodedRecords,
}
#[derive(Deserialize)]
struct EncodedRecords {
    items: Vec<Box<RawValue>>,
}

impl WebhookRuntime {
    fn accepting_delivery(&self) -> bool {
        self.owner
            .commands
            .lock()
            .map(|commands| commands.accepting)
            .unwrap_or(false)
    }
    fn reader<'a>(&'a self, dependencies: &'a DeliveryDependencies) -> ReadWebhookRecords<'a> {
        ReadWebhookRecords {
            admission: AdmitDelivery {
                credentials: self.owner.credentials.as_ref(),
                grants: dependencies.grants.as_ref(),
                conversations: dependencies.conversations.as_ref(),
                policy: dependencies.policy.as_ref(),
                clock: self.owner.clock.as_ref(),
                gateway: &dependencies.gateway,
            },
            source: dependencies.source.as_ref(),
            capacity: &dependencies.capacity,
            limits: Limits::new(
                MAX_RECORD_PAGE_RECORDS,
                MAX_RECORD_PAGE_PAYLOAD_BYTES,
                MAX_PHYSICAL_RECORD_PAYLOAD_BYTES,
            )
            .expect("canonical positive record ceilings"),
        }
    }
    pub(super) async fn delivery_loop(
        &self,
        dependencies: DeliveryDependencies,
    ) -> Result<(), CredentialAdminError> {
        let mut interval = nessa_timer::clock::interval(Duration::from_millis(250));
        let mut initiator = QueueInitiator::Restart;
        loop {
            if !self.accepting_delivery() {
                return self.settle_known().await;
            }
            match self.delivery_cycle(&dependencies, initiator).await {
                Ok(()) => {}
                Err(CycleFailure::Retry) => tracing::warn!(
                    "webhook local operation unavailable; retained sender will retry"
                ),
                Err(CycleFailure::Fatal) => return Err(CredentialAdminError::Unavailable),
            }
            initiator = QueueInitiator::Live;
            #[cfg(any(test, feature = "test-support"))]
            {
                self.owner.delivery_cycles.fetch_add(1, Ordering::SeqCst);
                self.owner.cycle_finished.notify_waiters();
            }
            tokio::select! {_=self.owner.wake.notified()=>{},_=interval.tick()=>{}}
        }
    }
    async fn delivery_cycle(
        &self,
        dependencies: &DeliveryDependencies,
        initiator: QueueInitiator,
    ) -> Result<(), CycleFailure> {
        let pending = self
            .owner
            .known
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_some();
        if pending && self.settle_known().await.is_err() {
            return Ok(());
        }
        self.owner
            .store
            .recover_live(self.owner.clock.unix_milliseconds())
            .await
            .map_err(store_failure)?;
        let intents = self.owner.store.intents().await.map_err(store_failure)?;
        for intent in intents {
            if !self.accepting_delivery() {
                return Ok(());
            }
            let Ok(credential) = CredentialId::new(&intent.issue.credential_id) else {
                tracing::warn!(
                    credential_id = %intent.issue.credential_id,
                    "webhook intent carries invalid credential id; skipping"
                );
                continue;
            };
            let Some(registration) = self
                .owner
                .store
                .registration(credential)
                .await
                .map_err(store_failure)?
            else {
                continue;
            };
            if self.registration_backed_off(registration.id, self.owner.clock.unix_milliseconds()) {
                continue;
            }
            match self
                .observe_stop(&registration, ExpiryObserver::Source(registration.id))
                .await?
            {
                StopObservationResult::StopAcknowledged => continue,
                StopObservationResult::NoStopObserved => {}
            }
            let conversations = match dependencies
                .grants
                .principal_conversations(
                    registration.target.principal.clone(),
                    registration.target.credential.clone(),
                    MAX_CURSORS,
                )
                .await
            {
                Ok(conversations) => conversations,
                Err(ConversationError::Capacity) => {
                    *self
                        .owner
                        .last_refusal
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner) =
                        Some(WebhookRefusal::SourceUnavailable);
                    continue;
                }
                Err(error) => {
                    *self
                        .owner
                        .last_refusal
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner) =
                        Some(WebhookRefusal::SourceUnavailable);
                    self.record_registration_failure(registration.id);
                    tracing::warn!(
                        registration = %registration.id,
                        ?error,
                        "webhook registration conversation listing failed; backing off registration"
                    );
                    continue;
                }
            };
            for (conversation, epoch) in conversations {
                if !self.accepting_delivery() {
                    return Ok(());
                }
                self.capture(dependencies, &registration, &conversation, epoch, initiator)
                    .await?;
            }
        }
        let mut skipped_backed_off = HashSet::new();
        for _ in 0..MAX_OUTBOX_WORKERS {
            if !self.accepting_delivery() {
                break;
            }
            let after = *self
                .owner
                .next_registration
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let now_ms = self.owner.clock.unix_milliseconds();
            let Some(pending) = self
                .owner
                .store
                .due_after(now_ms, after)
                .await
                .map_err(store_failure)?
                .into_iter()
                .next()
            else {
                break;
            };
            *self
                .owner
                .next_registration
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(pending.registration.id);
            if self.registration_backed_off(pending.registration.id, now_ms) {
                if !skipped_backed_off.insert(pending.registration.id) {
                    break;
                }
                continue;
            }
            self.send_pending(dependencies, pending).await?;
            if self
                .owner
                .known
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .is_some()
            {
                break;
            }
        }
        Ok(())
    }
    async fn capture(
        &self,
        dependencies: &DeliveryDependencies,
        registration: &Registration,
        conversation: &ConversationId,
        epoch: u64,
        initiator: QueueInitiator,
    ) -> Result<(), CycleFailure> {
        let checkpoint = self
            .owner
            .store
            .source_checkpoint(registration.id, conversation.clone())
            .await
            .map_err(store_failure)?;
        if checkpoint
            .as_ref()
            .is_some_and(|cursor| cursor.reset_required)
        {
            return Ok(());
        }
        let reader = self.reader(dependencies);
        let head = match reader
            .execute(registration, conversation, epoch, RecordReadOperation::Head)
            .await
        {
            Ok(head) => head,
            Err(WebhookReadFailure::Admission(AdmissionFailure::Refused)) => {
                self.observe_stop(registration, ExpiryObserver::Source(registration.id))
                    .await?;
                return Ok(());
            }
            Err(error) if self.transient_source(error) => return Ok(()),
            Err(error) => {
                self.record_registration_failure(registration.id);
                tracing::warn!(
                    registration = %registration.id,
                    conversation = %conversation,
                    ?error,
                    "webhook capture head read failed; backing off registration"
                );
                return Ok(());
            }
        };
        let (scope, target) = match head.value() {
            Ok(RecordReadValue::Head(value)) => (value.scope.clone(), value.head),
            _ => {
                self.record_registration_failure(registration.id);
                tracing::warn!(
                    registration = %registration.id,
                    conversation = %conversation,
                    "webhook capture received unexpected head response; backing off registration"
                );
                return Ok(());
            }
        };
        let after = self
            .owner
            .store
            .source_after(
                registration.id,
                conversation.clone(),
                checkpoint.clone(),
                scope.clone(),
                initiator,
                self.owner.clock.unix_milliseconds(),
            )
            .await;
        drop(head);
        let after = match after {
            Ok(after) => after,
            Err(OutboxError::ResetRequired) => return Ok(()),
            Err(OutboxError::Capacity | OutboxError::Conflict) => return Err(CycleFailure::Retry),
            Err(error) => return Err(store_failure(error)),
        };
        if after == target {
            return Ok(());
        }
        if after > target {
            self.record_registration_failure(registration.id);
            tracing::warn!(
                registration = %registration.id,
                conversation = %conversation,
                after,
                target,
                "webhook capture cursor ahead of source head; backing off registration"
            );
            return Ok(());
        }
        let request = PageRequest {
            scope,
            after,
            target,
            max_records: MAX_RECORD_PAGE_RECORDS,
            max_payload_bytes: MAX_RECORD_PAGE_PAYLOAD_BYTES,
            max_record_bytes: MAX_PHYSICAL_RECORD_PAYLOAD_BYTES,
        };
        let page = match reader
            .execute(
                registration,
                conversation,
                epoch,
                RecordReadOperation::Page(request.clone()),
            )
            .await
        {
            Ok(page) => page,
            Err(WebhookReadFailure::Admission(AdmissionFailure::Refused)) => return Ok(()),
            Err(error) if self.transient_source(error) => return Ok(()),
            Err(error) => {
                self.record_registration_failure(registration.id);
                tracing::warn!(
                    registration = %registration.id,
                    conversation = %conversation,
                    ?error,
                    "webhook capture page read failed; backing off registration"
                );
                return Ok(());
            }
        };
        let value = match page.value() {
            Ok(RecordReadValue::Page(value)) => value,
            _ => return Ok(()),
        };
        let Ok(encoded) = nessa_product_codecs::record_read::encode_page(
            "webhook-source",
            &request,
            value.clone(),
        ) else {
            self.record_registration_failure(registration.id);
            tracing::warn!(
                registration = %registration.id,
                conversation = %conversation,
                "webhook capture page encoding failed; backing off registration"
            );
            return Ok(());
        };
        let Ok(wire) = serde_json::from_str::<EncodedPage>(&encoded) else {
            self.record_registration_failure(registration.id);
            tracing::warn!(
                registration = %registration.id,
                conversation = %conversation,
                "webhook capture page decoding failed; backing off registration"
            );
            return Ok(());
        };
        if wire.payload.items.len() != value.records.len() {
            self.record_registration_failure(registration.id);
            tracing::warn!(
                registration = %registration.id,
                conversation = %conversation,
                "webhook capture record count mismatch; backing off registration"
            );
            return Ok(());
        }
        for (record, raw) in value.records.iter().zip(wire.payload.items.iter()) {
            if !self.accepting_delivery() || page.value().is_err() {
                break;
            }
            let at = self.owner.clock.unix_milliseconds();
            let Ok(message) = record_message(
                Uuid::new_v4(),
                at,
                &conversation.to_string(),
                request.scope.incarnation().as_str(),
                record.position,
                raw.get(),
            ) else {
                self.record_registration_failure(registration.id);
                tracing::warn!(
                    registration = %registration.id,
                    conversation = %conversation,
                    "webhook capture record message encoding failed; backing off registration"
                );
                return Ok(());
            };
            match self
                .owner
                .store
                .queue(QueuedRecord {
                    registration: registration.id,
                    conversation: conversation.clone(),
                    scope: request.scope.clone(),
                    expected_source: checkpoint.as_ref().map(|cursor| cursor.scope.clone()),
                    capture: checkpoint.as_ref().and_then(|cursor| cursor.reset),
                    expected_after: record.position - 1,
                    position: record.position,
                    epoch,
                    body: message.body().to_vec(),
                    id: message.id(),
                    observed_at_ms: at,
                    initiator,
                })
                .await
            {
                Ok(_) => {}
                Err(OutboxError::Capacity | OutboxError::Conflict | OutboxError::ResetRequired) => {
                    break
                }
                Err(error) => return Err(store_failure(error)),
            }
        }
        Ok(())
    }
    pub async fn admit_dispatch_before(
        &self,
        admission: &AdmitDelivery<'_>,
        target: &Target,
        conversation: &ConversationId,
        epoch: u64,
        deadline: Instant,
    ) -> Result<Option<DispatchAdmission>, AdmissionFailure> {
        let hold = DispatchAdmission::new();
        let admitted = {
            let work = admission.execute_dispatch(&hold, target, conversation, epoch);
            tokio::pin!(work);
            let admitted = tokio::select! {
                result = &mut work => Some(result),
                _ = clock::sleep_until(deadline) => None,
            };
            match admitted {
                None => {
                    hold.cancel();
                    #[cfg(any(test, feature = "test-support"))]
                    self.owner.dispatch_deadline.notify_one();
                    let _physical_result = work.await;
                    return Ok(None);
                }
                Some(result) => result,
            }
        };
        match admitted {
            Err(error) => {
                hold.cancel();
                Err(error)
            }
            Ok(()) if clock::now() >= deadline => {
                hold.cancel();
                Ok(None)
            }
            Ok(()) => Ok(Some(hold)),
        }
    }

    async fn observe_stop(
        &self,
        registration: &Registration,
        reader: ExpiryObserver,
    ) -> Result<StopObservationResult, CycleFailure> {
        ObserveRegistrationStop {
            credentials: self.owner.credentials.as_ref(),
            stops: self.owner.store.as_ref(),
            clock: self.owner.clock.as_ref(),
        }
        .execute(&registration.target.credential, reader)
        .await
        .map_err(|error| match error {
            StopFailure::Store(error) => store_failure(error),
            StopFailure::Access(_) => CycleFailure::Retry,
        })
    }
    pub(super) async fn settle_known(&self) -> Result<(), CredentialAdminError> {
        let selected = self
            .owner
            .known
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let Some(mut selected) = selected else {
            return Ok(());
        };
        let at = selected
            .at_ms
            .unwrap_or_else(|| self.owner.clock.unix_milliseconds());
        selected.at_ms = Some(at);
        *self
            .owner
            .known
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(selected.clone());
        match selected.outcome {
            PendingOutcome::Response(observed) => {
                let after = selected
                    .before
                    .observed(observed, at)
                    .map_err(|_| CredentialAdminError::Unavailable)?;
                self.owner
                    .store
                    .settle_response(&selected.attempt, &selected.before, &after, at)
                    .await
            }
            PendingOutcome::Unposted { sending, expired } => {
                self.owner
                    .store
                    .settle_unposted(&selected.attempt, &sending, expired, at)
                    .await
            }
        }
        .map_err(|_| CredentialAdminError::Unavailable)?;
        self.owner
            .known
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        self.owner
            .store
            .acknowledge_attempt(&selected.attempt)
            .map_err(|_| CredentialAdminError::Unavailable)?;
        Ok(())
    }
}

impl WebhookRuntime {
    fn transient_source(&self, error: WebhookReadFailure) -> bool {
        let reason = match error {
            WebhookReadFailure::Admission(AdmissionFailure::Unavailable) => {
                WebhookRefusal::AdmissionUnavailable
            }
            WebhookReadFailure::Source(
                RecordReadError::TemporarilyUnavailable
                | RecordReadError::SourcePreparing
                | RecordReadError::IdentityChanged,
            ) => WebhookRefusal::SourceUnavailable,
            _ => return false,
        };
        *self
            .owner
            .last_refusal
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(reason);
        true
    }

    fn registration_backed_off(&self, registration_id: Uuid, now_ms: u64) -> bool {
        self.owner
            .registration_backoff
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&registration_id)
            .is_some_and(|entry| now_ms < entry.next_at_ms)
    }

    fn record_registration_failure(&self, registration_id: Uuid) {
        let now_ms = self.owner.clock.unix_milliseconds();
        let mut backoff = self
            .owner
            .registration_backoff
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let entry = backoff
            .entry(registration_id)
            .or_insert(RegistrationBackoff {
                failures: 0,
                next_at_ms: now_ms,
            });
        entry.failures = entry.failures.saturating_add(1);
        let shift = entry.failures.saturating_sub(1).min(10);
        let delay_ms = INITIAL_BACKOFF_MS
            .saturating_mul(1u64 << shift)
            .min(MAX_BACKOFF_MS);
        entry.next_at_ms = now_ms.saturating_add(delay_ms);
    }

    fn clear_registration_backoff(&self, registration_id: Uuid) {
        self.owner
            .registration_backoff
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&registration_id);
    }
}

#[path = "delivery_send.rs"]
mod send;

#[cfg(test)]
#[path = "delivery_tests.rs"]
mod tests;
