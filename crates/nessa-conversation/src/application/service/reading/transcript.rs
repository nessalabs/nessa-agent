use super::super::{
    load_conversation, ConversationCaller, ConversationError, ConversationId, ConversationService,
};
use crate::application::{AccessAction, HeldRange, HeldRangeError};
use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_agent_domain::common::value_objects::Sha256Digest;
use nessa_projection::transcript::{
    page, uploads, PageError, TranscriptAttachmentRange, TranscriptPage,
};

pub const WHOAMI: &str = "whoami";
pub const READ: &str = "read_transcript";
pub const SEARCH: &str = "search_transcript";
pub const ATTACHMENT: &str = "read_attachment";
pub const OTHER_CHAT: &str = "threadId";

const CHUNK: usize = 21 * 1024;

impl ConversationService {
    pub async fn read_transcript(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        before: Option<u64>,
        limit: Option<u64>,
        include_tools: bool,
        query: Option<&str>,
    ) -> Result<TranscriptPage, ConversationError> {
        let _admission = self.admit().await?;
        self.check_view_access(id, caller).await?;
        let limit = limit.unwrap_or(10);
        if !(1..=50).contains(&limit)
            || query.is_some_and(|q| q.trim().is_empty() || q.chars().count() > 512)
        {
            return Err(ConversationError::InvalidInput);
        }
        let history = self.committed_history(id).await?;
        let query = query.map(|q| q.to_lowercase());
        let result = page(
            id,
            history.as_ref().and_then(|h| h.snapshot()),
            before,
            limit,
            include_tools || query.is_some(),
            query.as_deref(),
        )
        .map_err(|error| match error {
            PageError::InvalidCursor => ConversationError::InvalidInput,
            PageError::Unavailable => ConversationError::Unavailable,
        })?;
        self.check_view_access(id, caller).await?;
        Ok(result)
    }

    async fn check_attachment_access(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<(), ConversationError> {
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit_to(
            AccessAction::ArtifactRead,
            &record,
            &caller.organization_id,
            caller.answerer(),
        )?;
        Ok(())
    }

    pub async fn read_attachment(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        attachment_id: &str,
        offset: u64,
    ) -> Result<TranscriptAttachmentRange, ConversationError> {
        self.attachment_range(id, caller, attachment_id, offset, 0)
            .await
    }

    pub async fn attachment_range(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        attachment_id: &str,
        offset: u64,
        image_budget: usize,
    ) -> Result<TranscriptAttachmentRange, ConversationError> {
        let _admission = self.admit().await?;
        self.check_attachment_access(id, caller).await?;
        let digest =
            Sha256Digest::parse(attachment_id).map_err(|_| ConversationError::InvalidInput)?;
        let history = self.committed_history(id).await?;
        let (file, name) = history
            .as_ref()
            .and_then(|h| h.snapshot())
            .into_iter()
            .flat_map(|s| &s.invocations)
            .flat_map(uploads)
            .find(|(file, _)| file.digest() == &digest)
            .ok_or(ConversationError::AttachmentNotFound)?;
        let size = file.size();
        if offset >= size {
            return Err(ConversationError::InvalidInput);
        }
        let mime_type = file.media_type().as_str().to_owned();
        let store = self
            .inner
            .attachments
            .as_ref()
            .ok_or(ConversationError::Unavailable)?;
        let whole_image = offset == 0 && size <= image_budget as u64 && name.is_none();
        let max_bytes = if whole_image { image_budget } else { CHUNK };
        let range = HeldRange {
            organization_id: caller.organization_id.clone(),
            principal_id: self.owner_principal(id).await?.as_str().to_owned(),
            conversation_id: id.clone(),
            file,
            offset,
            max_bytes,
        };
        let bytes = if whole_image {
            store.read_held_whole(range).await
        } else {
            store.read_held(range).await
        }
        .map_err(|e| match e {
            HeldRangeError::NotHeld => ConversationError::AttachmentNotFound,
            HeldRangeError::Busy | HeldRangeError::Unavailable => ConversationError::Unavailable,
        })?;
        self.check_attachment_access(id, caller).await?;
        if bytes.is_empty() || bytes.len() > max_bytes || bytes.len() as u64 > size - offset {
            return Err(ConversationError::Unavailable);
        }
        let next = offset + bytes.len() as u64;
        Ok(TranscriptAttachmentRange {
            attachment_id: attachment_id.to_owned(),
            media_type: mime_type,
            size,
            offset,
            data: STANDARD.encode(bytes),
            next_offset: (next < size).then_some(next),
        })
    }
}
