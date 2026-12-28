use super::super::{
    load_conversation, ConversationCaller, ConversationError, ConversationId, ConversationService,
};
use nessa_artifacts::application::ChatArtifacts;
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
            .find(|side| side.creator == caller.principal_id)
            .map(|side| side.id.to_string()))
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
        if self.side_chat_of(source, caller).await?.is_some() {
            return Err(ConversationError::RequestConflict);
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
            match self.close_beside(side.id, by.clone(), artifacts).await {
                Ok(_)
                | Err(
                    ConversationError::NotFound
                    | ConversationError::Deleted
                    | ConversationError::DeletionIncomplete(_),
                ) => {}
                Err(error) => left = Err(error),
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
        Box::pin(async move { service.delete_with(side, by, artifacts).await })
    }
}
