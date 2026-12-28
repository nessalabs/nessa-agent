use super::{
    ConversationAdmissionSnapshot, ConversationError, ConversationRepository, ReviewNoticeClaim,
};
use crate::domain::Conversation;
use nessa_agent_ports::agent_execution::sessions::StorageError;
use nessa_conversation_core::ConversationId;
use std::sync::Arc;

pub fn validate_target(
    id: &ConversationId,
    record: &Conversation,
) -> Result<(), ConversationError> {
    if record.id() != id {
        return Err(ConversationError::Storage(StorageError::IdentityMismatch));
    }
    Ok(())
}

pub async fn load_conversation(
    repository: &dyn ConversationRepository,
    id: &ConversationId,
) -> Result<Option<Conversation>, ConversationError> {
    let record = repository.load(id).await?;
    if let Some(record) = record.as_ref() {
        validate_target(id, record)?;
    }
    Ok(record)
}

pub async fn load_conversations(
    repository: &dyn ConversationRepository,
    ids: &[ConversationId],
) -> Result<Vec<Option<Conversation>>, ConversationError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let records = repository.load_many(ids).await?;
    if records.len() != ids.len() {
        return Err(ConversationError::Storage(StorageError::IdentityMismatch));
    }
    for (id, record) in ids.iter().zip(&records) {
        if let Some(record) = record.as_ref() {
            validate_target(id, record)?;
        }
    }
    Ok(records)
}

#[derive(Clone)]
pub struct ConversationMetadataReader {
    repository: Arc<dyn ConversationRepository>,
}

impl ConversationMetadataReader {
    pub fn new(repository: Arc<dyn ConversationRepository>) -> Self {
        Self { repository }
    }

    #[allow(dead_code)]
    pub async fn load(
        &self,
        id: &ConversationId,
    ) -> Result<Option<Conversation>, ConversationError> {
        Ok(self
            .load_admission(id)
            .await?
            .map(ConversationAdmissionSnapshot::into_conversation))
    }

    pub async fn load_admission(
        &self,
        id: &ConversationId,
    ) -> Result<Option<ConversationAdmissionSnapshot>, ConversationError> {
        let snapshot = self.repository.load_admission_snapshot(id).await?;
        if let Some(snapshot) = snapshot.as_ref() {
            validate_target(id, snapshot.conversation())?;
            if snapshot.token().conversation_id() != id {
                return Err(ConversationError::Storage(StorageError::IdentityMismatch));
            }
        }
        Ok(snapshot)
    }

    pub async fn review_claim_current(
        &self,
        claim: &ReviewNoticeClaim,
    ) -> Result<bool, ConversationError> {
        let fresh = self.load_admission(claim.conversation_id()).await?;
        Ok(fresh
            .and_then(|snapshot| snapshot.review_claim())
            .as_ref()
            .is_some_and(|current| current == claim))
    }
}
