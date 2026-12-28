use super::{RecordReadFuture, RecordReadLease, RecordReadOperation, RecordReadResponse};
use nessa_auth_ports::{domain::OrganizationId, domain::PrincipalId};
use nessa_conversation_core::ConversationId;
use nessa_session_view::read_scope::ReadRefusal;
use nessa_sync::replication::domain::{Id, Scope};
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrincipalRecordScope {
    registration: Uuid,
    principal: PrincipalId,
    organization: OrganizationId,
    owner: PrincipalId,
    conversation: ConversationId,
    epoch: u64,
}
impl PrincipalRecordScope {
    pub fn new(
        registration: Uuid,
        principal: PrincipalId,
        organization: OrganizationId,
        owner: PrincipalId,
        conversation: ConversationId,
        epoch: u64,
    ) -> Self {
        Self {
            registration,
            principal,
            organization,
            owner,
            conversation,
            epoch,
        }
    }
    pub fn principal(&self) -> &PrincipalId {
        &self.principal
    }
    pub fn organization(&self) -> &OrganizationId {
        &self.organization
    }
    pub fn owner(&self) -> &PrincipalId {
        &self.owner
    }
    pub fn conversation(&self) -> &ConversationId {
        &self.conversation
    }
    pub fn selector(&self) -> (Id, Id) {
        (
            Id::new(self.registration.to_string()).expect("bounded UUID selector"),
            Id::new(format!("epoch-{}", self.epoch)).expect("bounded numeric epoch"),
        )
    }
    pub fn validate(&self, scope: &Scope) -> Result<(), ReadRefusal> {
        let (subject, epoch) = self.selector();
        if scope.receiver() != &subject {
            return Err(ReadRefusal::WrongReceiver);
        }
        if scope.access_epoch() != &epoch {
            return Err(ReadRefusal::StaleEpoch);
        }
        if scope.stream().as_str() != self.conversation.to_string() {
            return Err(ReadRefusal::WrongOwner);
        }
        Ok(())
    }
}

pub trait PrincipalRecordReadSource: Send + Sync {
    fn read_principal<'a>(
        &'a self,
        admitted: PrincipalRecordScope,
        operation: RecordReadOperation,
        lease: RecordReadLease,
    ) -> RecordReadFuture<'a, RecordReadResponse>;
}
