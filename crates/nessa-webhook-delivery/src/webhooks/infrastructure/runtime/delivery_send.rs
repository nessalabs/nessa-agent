use super::{
    store_failure, CycleFailure, DeliveryDependencies, PendingOutcome, PendingSettlement,
    WebhookRuntime,
};
use crate::webhooks::application::{AdmissionFailure, WebhookReadFailure};
use nessa_contract_desk::shapes::WebhookRefusal;
use nessa_conversation::application::{RecordReadOperation, RecordReadValue};
use nessa_timer::clock;
use nessa_webhooks::application::{
    observation, DeliveryCause, ExpiryObserver, Message, Outbox, OutboxError, PendingDelivery,
    PrepareFailure, QueueInitiator, POST_DEADLINE,
};
use nessa_webhooks::domain::Observation;
use std::sync::PoisonError;

impl WebhookRuntime {
    pub(super) async fn send_pending(
        &self,
        dependencies: &DeliveryDependencies,
        pending: PendingDelivery,
    ) -> Result<(), CycleFailure> {
        let checkpoint = self
            .owner
            .store
            .source_checkpoint(pending.registration.id, pending.conversation.clone())
            .await
            .map_err(store_failure)?;
        if checkpoint
            .as_ref()
            .is_some_and(|cursor| cursor.reset_required)
        {
            return Ok(());
        }
        let prepared = match dependencies
            .http
            .prepare(&pending.registration.destination)
            .await
        {
            Ok(prepared) => prepared,
            Err(
                reason @ (PrepareFailure::Busy
                | PrepareFailure::Unavailable
                | PrepareFailure::TimedOut
                | PrepareFailure::Destination),
            ) => {
                *self
                    .owner
                    .last_refusal
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner) = Some(match reason {
                    PrepareFailure::Busy => WebhookRefusal::PreparationBusy,
                    PrepareFailure::Unavailable => WebhookRefusal::PreparationUnavailable,
                    PrepareFailure::TimedOut => WebhookRefusal::PreparationTimedOut,
                    PrepareFailure::Destination => WebhookRefusal::DestinationRefused,
                });
                self.record_registration_failure(pending.registration.id);
                tracing::warn!(registration = %pending.registration.id, ?reason,
                    "webhook preparation refused; backing off registration");
                return Ok(());
            }
        };
        let reader = self.reader(dependencies);
        let head = match reader
            .execute(
                &pending.registration,
                &pending.conversation,
                pending.delivery.epoch(),
                RecordReadOperation::Head,
            )
            .await
        {
            Ok(head) => head,
            Err(WebhookReadFailure::Admission(AdmissionFailure::Refused)) => {
                let Ok(refused) = pending.delivery.refused() else {
                    self.record_registration_failure(pending.registration.id);
                    tracing::warn!(
                        registration = %pending.registration.id,
                        "webhook delivery refusal transition failed; backing off registration"
                    );
                    return Ok(());
                };
                let refused = self
                    .owner
                    .store
                    .transition(
                        &pending.delivery,
                        &refused,
                        DeliveryCause::Refused,
                        self.owner.clock.unix_milliseconds(),
                    )
                    .await;
                match refused {
                    Ok(()) | Err(OutboxError::Conflict) => {}
                    Err(error) => return Err(store_failure(error)),
                }
                self.observe_stop(
                    &pending.registration,
                    ExpiryObserver::Delivery(pending.delivery.id()),
                )
                .await?;
                return Ok(());
            }
            Err(error) if self.transient_source(error) => return Ok(()),
            Err(error) => {
                self.record_registration_failure(pending.registration.id);
                tracing::warn!(
                    registration = %pending.registration.id,
                    conversation = %pending.conversation,
                    ?error,
                    "webhook delivery head read failed; backing off registration"
                );
                return Ok(());
            }
        };
        let (scope, source_head) = match head.value() {
            Ok(RecordReadValue::Head(value)) => (value.scope.clone(), value.head),
            _ => {
                self.record_registration_failure(pending.registration.id);
                tracing::warn!(
                    registration = %pending.registration.id,
                    conversation = %pending.conversation,
                    "webhook delivery received unexpected head response; backing off registration"
                );
                return Ok(());
            }
        };
        drop(head);
        match self
            .owner
            .store
            .source_after(
                pending.registration.id,
                pending.conversation.clone(),
                checkpoint,
                scope.clone(),
                QueueInitiator::Live,
                self.owner.clock.unix_milliseconds(),
            )
            .await
        {
            Ok(_) => {}
            Err(OutboxError::ResetRequired) => return Ok(()),
            Err(OutboxError::Conflict | OutboxError::Capacity) => return Err(CycleFailure::Retry),
            Err(error) => return Err(store_failure(error)),
        }
        if scope != pending.scope || source_head < pending.position {
            self.record_registration_failure(pending.registration.id);
            tracing::warn!(
                registration = %pending.registration.id,
                conversation = %pending.conversation,
                source_head,
                position = pending.position,
                "webhook delivery source scope or head diverged; backing off registration"
            );
            return Ok(());
        }
        let deadline = clock::now() + POST_DEADLINE;
        let hold = match self
            .admit_dispatch_before(
                &reader.admission,
                &pending.registration.target,
                &pending.conversation,
                pending.delivery.epoch(),
                deadline,
            )
            .await
        {
            Ok(Some(hold)) => hold,
            Ok(None) => return Ok(()),
            Err(AdmissionFailure::Refused) => {
                self.observe_stop(
                    &pending.registration,
                    ExpiryObserver::Delivery(pending.delivery.id()),
                )
                .await?;
                return Ok(());
            }
            Err(AdmissionFailure::Unavailable) => {
                *self
                    .owner
                    .last_refusal
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner) =
                    Some(WebhookRefusal::AdmissionUnavailable);
                return Err(CycleFailure::Retry);
            }
        };
        let at = self.owner.clock.unix_milliseconds();
        let Ok(sending) = pending.delivery.admit(pending.delivery.epoch(), at) else {
            self.record_registration_failure(pending.registration.id);
            tracing::warn!(
                registration = %pending.registration.id,
                "webhook delivery admit transition failed; backing off registration"
            );
            return Ok(());
        };
        let attempt = self.owner.store.delivery_attempt(
            pending.registration.id,
            pending.delivery.clone(),
            pending.capture,
        );
        *self
            .owner
            .known
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(PendingSettlement {
            attempt: attempt.clone(),
            before: pending.delivery.clone(),
            outcome: PendingOutcome::Unposted {
                sending: sending.clone(),
                expired: false,
            },
            at_ms: None,
        });
        let write = self
            .owner
            .store
            .admit_before(&attempt, &sending, at, deadline);
        tokio::pin!(write);
        let receipt = tokio::select! {
            result = &mut write => Some(result),
            _ = clock::sleep_until(deadline) => None,
        };
        if receipt.is_none() {
            drop(prepared);
            hold.cancel();
            #[cfg(any(test, feature = "test-support"))]
            self.owner.dispatch_deadline.notify_one();
            let _physical_result = write.await;
            let _ = self.settle_known().await;
            return Ok(());
        }
        if let Some(Err(error)) = receipt {
            drop(prepared);
            let settlement = self.settle_known();
            tokio::pin!(settlement);
            let settled = tokio::select! {
                result = &mut settlement => Some(result),
                _ = clock::sleep_until(deadline) => None,
            };
            hold.cancel();
            if settled.is_none() {
                let _ = settlement.await;
            }
            return if error == OutboxError::Invalid {
                Err(CycleFailure::Fatal)
            } else {
                Ok(())
            };
        }
        let expired = !hold.is_valid_at(self.owner.clock.unix_seconds());
        if expired || clock::now() >= deadline {
            if expired {
                if let Some(known) = self
                    .owner
                    .known
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .as_mut()
                {
                    known.outcome = PendingOutcome::Unposted {
                        sending: sending.clone(),
                        expired: true,
                    };
                }
            }
            drop(prepared);
            hold.cancel();
            let _ = self.settle_known().await;
            self.observe_stop(
                &pending.registration,
                ExpiryObserver::Delivery(sending.id()),
            )
            .await?;
            return Ok(());
        }
        let Some(timestamp_ms) = sending.timestamp_ms() else {
            drop(prepared);
            hold.cancel();
            let _ = self.settle_known().await;
            self.record_registration_failure(pending.registration.id);
            return Ok(());
        };
        let Ok(message) = Message::encoded(sending.id(), timestamp_ms, pending.body) else {
            drop(prepared);
            hold.cancel();
            let _ = self.settle_known().await;
            self.record_registration_failure(pending.registration.id);
            return Ok(());
        };
        let observed = {
            let post = prepared.post(&pending.registration.key, &message);
            tokio::pin!(post);
            tokio::select! {
                biased;
                actual = &mut post => observation(actual),
                _ = clock::sleep_until(deadline) => Observation::TimedOut,
            }
        };
        self.clear_registration_backoff(pending.registration.id);
        *self
            .owner
            .known
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(PendingSettlement {
            attempt: attempt.clone(),
            before: sending.clone(),
            outcome: PendingOutcome::Response(observed),
            at_ms: None,
        });
        hold.cancel();
        let settled = self.settle_known().await;
        if settled.is_err() {
            tracing::warn!("webhook response retained for local settlement; no repeat POST");
        }
        Ok(())
    }
}
