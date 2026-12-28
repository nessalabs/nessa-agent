use super::{
    ArtifactBytes, ArtifactReadError, AttachmentArtifacts, ConversationOwnership, Ownership,
};
use crate::domain::Attachment;
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_conversation_core::ConversationId;
use std::{sync::Arc, time::Duration};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeldReadError {
    InvalidRequest,
    ConversationNotFound,
    ConversationDeleted,
    NotHeld,
    Busy,
    Unavailable,
    OwnershipUnavailable,
}

#[derive(Clone)]
pub struct HeldReads {
    source: Arc<dyn AttachmentArtifacts>,
    ownership: Arc<dyn ConversationOwnership>,
}

impl HeldReads {
    pub const MAX_RANGE_BYTES: usize = 32 * 1024;
    pub const BUSY_WAIT: Duration = Duration::from_secs(2);
    pub const CONCURRENT_READS: usize = 4;

    pub fn new(
        source: Arc<dyn AttachmentArtifacts>,
        ownership: Arc<dyn ConversationOwnership>,
    ) -> Self {
        Self { source, ownership }
    }

    pub async fn read(
        &self,
        organization: &OrganizationId,
        principal: &PrincipalId,
        conversation: &ConversationId,
        stored: &Attachment,
        offset: u64,
        max_bytes: usize,
    ) -> Result<ArtifactBytes, HeldReadError> {
        match self
            .ownership
            .owns(organization, principal, conversation)
            .await
        {
            Ok(Ownership::Owned(_)) => {}
            Ok(Ownership::NotFound) => return Err(HeldReadError::ConversationNotFound),
            Ok(Ownership::Deleted) => return Err(HeldReadError::ConversationDeleted),
            Err(_) => return Err(HeldReadError::OwnershipUnavailable),
        }
        self.read_range(organization, conversation, stored, offset, max_bytes)
            .await
    }

    pub async fn read_admitted(
        &self,
        organization: &OrganizationId,
        conversation: &ConversationId,
        stored: &Attachment,
        offset: u64,
        max_bytes: usize,
    ) -> Result<ArtifactBytes, HeldReadError> {
        self.read_range(organization, conversation, stored, offset, max_bytes)
            .await
    }

    async fn read_range(
        &self,
        organization: &OrganizationId,
        conversation: &ConversationId,
        stored: &Attachment,
        offset: u64,
        max_bytes: usize,
    ) -> Result<ArtifactBytes, HeldReadError> {
        if max_bytes == 0 || max_bytes > Self::MAX_RANGE_BYTES || offset >= stored.size() {
            return Err(HeldReadError::InvalidRequest);
        }
        self.source
            .read_held(
                organization,
                conversation,
                stored,
                offset,
                max_bytes,
                Self::BUSY_WAIT,
            )
            .await
            .map_err(refusal)
    }

    pub async fn shutdown(&self) -> Result<(), ArtifactReadError> {
        self.source.shutdown().await
    }
}

fn refusal(error: ArtifactReadError) -> HeldReadError {
    match error {
        ArtifactReadError::Busy => HeldReadError::Busy,
        ArtifactReadError::Missing | ArtifactReadError::Deleted | ArtifactReadError::Changed => {
            HeldReadError::NotHeld
        }
        ArtifactReadError::InvalidRequest
        | ArtifactReadError::Unavailable
        | ArtifactReadError::WorkerPanicked => HeldReadError::Unavailable,
    }
}
