use super::super::{
    load_conversation, ConversationCaller, ConversationError, ConversationId, ConversationService,
};
use crate::domain::Conversation;
use nessa_artifacts::application::ChatArtifacts;
use nessa_session_view::domain::ConversationSummary;
use nessa_session_view::view::OwnerAsk;
use std::future::Future;
use std::pin::Pin;
use tokio::sync::OwnedMutexGuard;

impl ConversationService {
    pub(in crate::application::service) async fn side_chat_of(
        &self,
        source: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<Option<String>, ConversationError> {
        let beside = self.inner.metadata.side_chats(source).await?;
        Ok(beside
            .into_iter()
            .find(|side| side.begun && side.creator == caller.principal_id)
            .map(|side| side.id.to_string()))
    }

    pub(in crate::application::service) async fn side_ask_of(
        &self,
        record: &Conversation,
        caller: &ConversationCaller,
    ) -> Result<Option<OwnerAsk>, ConversationError> {
        if record.side_of().is_none() {
            return Ok(None);
        }
        let summary = self.inner.summaries.load(record.id()).await?;
        Ok(summary
            .as_ref()
            .and_then(ConversationSummary::ask)
            .filter(|ask| self.ask_is_for(record, ask.asked_of.as_deref(), caller))
            .cloned())
    }

    pub async fn chat_holding(
        &self,
        id: &ConversationId,
    ) -> Result<ConversationId, ConversationError> {
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        Ok(record.side_of().unwrap_or(id).clone())
    }

    pub(in crate::application::service) async fn hold_beside(
        &self,
        source: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<OwnedMutexGuard<()>, ConversationError> {
        let held = self.inner.records.creation().lock(source).await;
        let record = load_conversation(self.inner.metadata.as_ref(), source)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit(&record, caller)?;
        if record.side_of().is_some() {
            return Err(ConversationError::InvalidInput);
        }
        let summary = self.inner.summaries.load(source).await?;
        if summary.is_some_and(|summary| summary.archived()) {
            return Err(ConversationError::InvalidInput);
        }
        for side in self.inner.metadata.side_chats(source).await? {
            if side.creator != caller.principal_id {
                continue;
            }
            let starting = self.inner.records.forks().is_taken(&side.id);
            if starting || self.inner.summaries.load(&side.id).await?.is_some() {
                return Err(ConversationError::RequestConflict);
            }
            self.close_beside(side.id, caller.clone(), ChatArtifacts::Keep)
                .await
                .or_else(ended)?;
        }
        Ok(held)
    }

    pub(in crate::application::service) async fn close_side_chats(
        &self,
        source: &ConversationId,
        by: &ConversationCaller,
        artifacts: ChatArtifacts,
    ) -> Result<(), ConversationError> {
        let mut left = Ok(());
        for side in self.inner.metadata.side_chats(source).await? {
            let closed = self.close_beside(side.id, by.clone(), artifacts).await;
            if let Err(error) = closed.or_else(ended) {
                left = Err(error);
            }
        }
        left
    }

    fn close_beside(
        &self,
        side: ConversationId,
        by: ConversationCaller,
        artifacts: ChatArtifacts,
    ) -> Pin<Box<dyn Future<Output = Result<bool, ConversationError>> + Send>> {
        let service = self.clone();
        Box::pin(async move { service.delete_beside(side, by, artifacts).await })
    }
}

fn ended(error: ConversationError) -> Result<bool, ConversationError> {
    match error {
        ConversationError::NotFound
        | ConversationError::Deleted
        | ConversationError::DeletionIncomplete(_) => Ok(false),
        error => Err(error),
    }
}
