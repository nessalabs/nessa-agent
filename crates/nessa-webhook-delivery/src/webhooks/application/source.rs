use super::{AdmissionFailure, AdmitDelivery, DeliveryHold};
use nessa_auth_ports::application::ports::Clock;
use nessa_conversation::application::{
    PrincipalRecordReadSource, PrincipalRecordScope, RecordReadError, RecordReadLease,
    RecordReadOperation, RecordReadResponse, RecordReadValue,
};
use nessa_session_view::domain::ConversationId;
use nessa_session_view::read_scope::ReadRefusal;
use nessa_sync::replication::domain::{
    validate_page, validate_page_request, Checkpoint, Limits, Page,
};
use nessa_webhooks::application::Registration;
use std::sync::{Arc, Mutex};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WebhookReadFailure {
    Admission(AdmissionFailure),
    Source(RecordReadError),
}

pub struct WebhookRecords<'a> {
    response: RecordReadResponse,
    ownership: Arc<Mutex<(DeliveryHold, OwnedSemaphorePermit)>>,
    clock: &'a dyn Clock,
}
impl WebhookRecords<'_> {
    pub fn value(&self) -> Result<&RecordReadValue, WebhookReadFailure> {
        let owned = self
            .ownership
            .lock()
            .map_err(|_| WebhookReadFailure::Admission(AdmissionFailure::Unavailable))?;
        if !owned.0.is_valid_at(self.clock.unix_seconds()) {
            return Err(WebhookReadFailure::Admission(AdmissionFailure::Refused));
        }
        Ok(&self.response.value)
    }
}

pub struct ReadWebhookRecords<'a> {
    pub admission: AdmitDelivery<'a>,
    pub source: &'a dyn PrincipalRecordReadSource,
    pub capacity: &'a Arc<Semaphore>,
    pub limits: Limits,
}
impl<'a> ReadWebhookRecords<'a> {
    pub async fn execute(
        &self,
        registration: &Registration,
        conversation: &ConversationId,
        epoch: u64,
        operation: RecordReadOperation,
    ) -> Result<WebhookRecords<'a>, WebhookReadFailure> {
        let permit = self
            .capacity
            .clone()
            .try_acquire_owned()
            .map_err(|_| WebhookReadFailure::Source(RecordReadError::TemporarilyUnavailable))?;
        let hold = self
            .admission
            .execute(&registration.target, conversation, epoch)
            .await
            .map_err(WebhookReadFailure::Admission)?;
        let target = &registration.target;
        let selected = PrincipalRecordScope::new(
            registration.id,
            target.principal.clone(),
            target.organization.clone(),
            target.owner.clone(),
            conversation.clone(),
            epoch,
        );
        let expected = match &operation {
            RecordReadOperation::Head => None,
            RecordReadOperation::Page(request) => {
                selected.validate(&request.scope).map_err(refused)?;
                validate_page_request(request, self.limits)
                    .map_err(|_| WebhookReadFailure::Source(RecordReadError::InvalidRequest))?;
                Some(request.clone())
            }
        };
        let ownership = Arc::new(Mutex::new((hold, permit)));
        let mut response = self
            .source
            .read_principal(
                selected.clone(),
                operation,
                RecordReadLease::new(ownership.clone()),
            )
            .await
            .map_err(WebhookReadFailure::Source)?;
        let scope = match (&expected, &response.value) {
            (None, RecordReadValue::Head(head)) => &head.scope,
            (Some(request), RecordReadValue::Page(page)) if &page.request == request => {
                &page.request.scope
            }
            _ => return Err(refused(ReadRefusal::Unverifiable)),
        };
        selected.validate(scope).map_err(refused)?;
        if let Some(request) = expected {
            let RecordReadValue::Page(page) = response.value else {
                unreachable!("checked page variant")
            };
            let plan = validate_page(
                &Checkpoint::new(request.scope.clone(), request.after),
                &request,
                page,
                self.limits,
            )
            .map_err(|_| refused(ReadRefusal::Unverifiable))?;
            let (_, _, records) = plan.into_parts();
            response.value = RecordReadValue::Page(Page { request, records });
        }
        let result = WebhookRecords {
            response,
            ownership,
            clock: self.admission.clock,
        };
        result.value()?;
        Ok(result)
    }
}
fn refused(reason: ReadRefusal) -> WebhookReadFailure {
    WebhookReadFailure::Source(RecordReadError::Admission(reason))
}
