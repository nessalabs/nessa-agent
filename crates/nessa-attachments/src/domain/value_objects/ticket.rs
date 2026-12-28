use super::{Attachment, Caller, ImageModel};
use crate::domain::AttachmentError;
use nessa_agent_domain::common::value_objects::Sha256Digest;
use nessa_auth_ports::domain::OrganizationId;
use nessa_conversation_core::ConversationId;
use std::fmt;
use subtle::ConstantTimeEq;

pub const TICKET_LIFETIME_MS: u64 = 5 * 60 * 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TicketLifetime {
    issued_at_ms: u64,
    expires_at_ms: u64,
}
impl TicketLifetime {
    pub fn starting(now_ms: u64) -> Result<Self, AttachmentError> {
        let expires_at_ms = now_ms
            .checked_add(TICKET_LIFETIME_MS)
            .ok_or(AttachmentError::Lifetime)?;
        Ok(Self {
            issued_at_ms: now_ms,
            expires_at_ms,
        })
    }
    pub fn is_usable_at(&self, now_ms: u64) -> bool {
        now_ms <= self.expires_at_ms
    }
    pub fn issued_at_ms(&self) -> u64 {
        self.issued_at_ms
    }
    pub fn expires_at_ms(&self) -> u64 {
        self.expires_at_ms
    }
}

#[derive(Clone, Copy)]
pub struct TicketFingerprint([u8; 32]);
impl TicketFingerprint {
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }
    pub fn matches(&self, other: &Self) -> bool {
        self.0.ct_eq(&other.0).into()
    }
}
impl fmt::Debug for TicketFingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("TicketFingerprint(..)")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UploadMismatch {
    Size,
    Digest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UploadTicket {
    organization_id: OrganizationId,
    conversation_id: ConversationId,
    attachment: Attachment,
    caller: Caller,
    lifetime: TicketLifetime,
    image_model: Option<ImageModel>,
}
impl UploadTicket {
    pub fn new(
        organization_id: OrganizationId,
        conversation_id: ConversationId,
        attachment: Attachment,
        caller: Caller,
        lifetime: TicketLifetime,
    ) -> Self {
        Self {
            organization_id,
            conversation_id,
            attachment,
            caller,
            lifetime,
            image_model: None,
        }
    }
    pub fn fitting(self, image_model: Option<ImageModel>) -> Self {
        Self {
            image_model,
            ..self
        }
    }
    pub fn image_model(&self) -> Option<&ImageModel> {
        self.image_model.as_ref()
    }
    pub fn organization_id(&self) -> &OrganizationId {
        &self.organization_id
    }
    pub fn conversation_id(&self) -> &ConversationId {
        &self.conversation_id
    }
    pub fn attachment(&self) -> &Attachment {
        &self.attachment
    }
    pub fn caller(&self) -> &Caller {
        &self.caller
    }
    pub fn lifetime(&self) -> TicketLifetime {
        self.lifetime
    }
    pub fn repeats(&self, other: &Self) -> bool {
        self.organization_id == other.organization_id
            && self.conversation_id == other.conversation_id
            && self.attachment == other.attachment
            && self.caller == other.caller
    }
    pub fn is_exceeded_by(&self, received: u64) -> bool {
        received > self.attachment.size()
    }
    pub fn check_received(&self, size: u64, digest: Sha256Digest) -> Result<(), UploadMismatch> {
        if size != self.attachment.size() {
            return Err(UploadMismatch::Size);
        }
        if digest != self.attachment.digest() {
            return Err(UploadMismatch::Digest);
        }
        Ok(())
    }
}
