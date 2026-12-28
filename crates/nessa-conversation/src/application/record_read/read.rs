use super::super::{AdmitPassiveRead, PassiveRead};
use nessa_auth_ports::application::session::AuthenticatedSession;
use nessa_conversation_core::ConversationId;
use nessa_session_view::read_scope::{
    passive_read_selector, validate_record_selector, ReadRefusal, ReceiverReadScope,
};
use nessa_sync::replication::domain::{CapabilityError, Page, PageRequest, Scope};
use std::{future::Future, pin::Pin, time::Duration};

pub const DISCOVERY_STEPS_PER_READ: usize = 128;
pub const READ_WORK_BUDGET: Duration = Duration::from_millis(200);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordReadError {
    Incompatible(CapabilityError),
    Admission(ReadRefusal),
    InvalidRequest,
    IdentityChanged,
    HistoryPruned,
    RecordTooLarge,
    TemporarilyUnavailable,
    WorkerPanicked,
    ReadTimeout,
    SourcePreparing,
}

pub enum RecordReadOperation {
    Head,
    Page(PageRequest),
}

pub struct RecordHead {
    pub scope: Scope,
    pub head: u64,
}

pub enum RecordReadValue {
    Head(RecordHead),
    Page(Page),
}

pub struct RecordReadLease {
    _token: Box<dyn Send>,
}

impl RecordReadLease {
    pub fn new<T: Send + 'static>(token: T) -> Self {
        Self {
            _token: Box::new(token),
        }
    }
}

pub struct RecordReadResponse {
    pub value: RecordReadValue,
    pub lease: RecordReadLease,
}

pub type RecordReadFuture<'a, T> =
    Pin<Box<dyn Future<Output = Result<T, RecordReadError>> + Send + 'a>>;

pub trait RecordReadSource: Send + Sync {
    fn read<'a>(
        &'a self,
        admitted: ReceiverReadScope,
        operation: RecordReadOperation,
        lease: RecordReadLease,
    ) -> RecordReadFuture<'a, RecordReadResponse>;
}

pub struct ReadRecords<'a> {
    pub admission: AdmitPassiveRead<'a>,
    pub source: &'a dyn RecordReadSource,
}

impl ReadRecords<'_> {
    pub async fn execute(
        &self,
        session: &AuthenticatedSession,
        conversation: &ConversationId,
        receiver_id: &str,
        access_epoch: u64,
        operation: RecordReadOperation,
        lease: RecordReadLease,
    ) -> Result<RecordReadResponse, RecordReadError> {
        let read = match &operation {
            RecordReadOperation::Head => PassiveRead::RecordHead,
            RecordReadOperation::Page(_) => PassiveRead::RecordPage,
        };
        let admitted = self
            .admission
            .execute(session, conversation, receiver_id, access_epoch, read)
            .await
            .map_err(RecordReadError::Admission)?;
        passive_read_selector(&admitted.receiver_id, admitted.access_epoch)
            .map_err(RecordReadError::Admission)?;
        let expected = match &operation {
            RecordReadOperation::Head => None,
            RecordReadOperation::Page(request) => {
                validate_record_selector(&admitted, &request.scope)
                    .map_err(RecordReadError::Admission)?;
                Some(request.clone())
            }
        };
        let response = self.source.read(admitted.clone(), operation, lease).await?;
        let scope = match (&expected, &response.value) {
            (None, RecordReadValue::Head(head)) => &head.scope,
            (Some(request), RecordReadValue::Page(page)) if &page.request == request => {
                &page.request.scope
            }
            _ => return Err(RecordReadError::Admission(ReadRefusal::Unverifiable)),
        };
        validate_record_selector(&admitted, scope).map_err(RecordReadError::Admission)?;
        Ok(response)
    }
}
