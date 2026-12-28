use crate::domain::{Attachment, Caller, UploadTicket};
use nessa_auth_ports::domain::OrganizationId;
use nessa_conversation_core::ConversationId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoldState {
    Absent,
    Pending,
    Held,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetiredFrom {
    Pending,
    Held,
}
impl From<RetiredFrom> for HoldState {
    fn from(value: RetiredFrom) -> Self {
        match value {
            RetiredFrom::Pending => Self::Pending,
            RetiredFrom::Held => Self::Held,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hold {
    organization_id: OrganizationId,
    conversation_id: ConversationId,
    uploaded: Attachment,
    stored: Attachment,
    uploaded_by: Caller,
    ticket_issued_at_ms: u64,
    uploaded_at_ms: u64,
}
impl Hold {
    pub fn from_upload(
        ticket: &UploadTicket,
        stored: Attachment,
        uploaded_at_ms: u64,
    ) -> Option<Self> {
        Self::restore(
            ticket.organization_id().clone(),
            ticket.conversation_id().clone(),
            ticket.attachment().clone(),
            stored,
            ticket.caller().clone(),
            ticket.lifetime().issued_at_ms(),
            uploaded_at_ms,
        )
    }
    pub fn restore(
        organization_id: OrganizationId,
        conversation_id: ConversationId,
        uploaded: Attachment,
        stored: Attachment,
        uploaded_by: Caller,
        ticket_issued_at_ms: u64,
        uploaded_at_ms: u64,
    ) -> Option<Self> {
        let possible = if uploaded.media_type().is_image() {
            stored.as_image().is_some()
        } else {
            uploaded == stored
        };
        possible.then_some(Self {
            organization_id,
            conversation_id,
            uploaded,
            stored,
            uploaded_by,
            ticket_issued_at_ms,
            uploaded_at_ms,
        })
    }
    pub fn organization_id(&self) -> &OrganizationId {
        &self.organization_id
    }
    pub fn conversation_id(&self) -> &ConversationId {
        &self.conversation_id
    }
    pub fn uploaded(&self) -> &Attachment {
        &self.uploaded
    }
    pub fn stored(&self) -> &Attachment {
        &self.stored
    }
    pub fn uploaded_by(&self) -> &Caller {
        &self.uploaded_by
    }
    pub fn ticket_issued_at_ms(&self) -> u64 {
        self.ticket_issued_at_ms
    }
    pub fn uploaded_at_ms(&self) -> u64 {
        self.uploaded_at_ms
    }
    fn belongs_to(
        &self,
        organization_id: &OrganizationId,
        conversation_id: &ConversationId,
    ) -> bool {
        self.organization_id == *organization_id && self.conversation_id == *conversation_id
    }
    pub fn keeps(
        &self,
        organization_id: &OrganizationId,
        conversation_id: &ConversationId,
        stored: &Attachment,
    ) -> bool {
        self.belongs_to(organization_id, conversation_id) && self.stored == *stored
    }
    pub fn came_from(
        &self,
        organization_id: &OrganizationId,
        conversation_id: &ConversationId,
        uploaded: &Attachment,
    ) -> bool {
        self.belongs_to(organization_id, conversation_id) && self.uploaded == *uploaded
    }
}
