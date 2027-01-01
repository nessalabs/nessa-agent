use nessa_agent_domain::agent_execution::prompts::{ArtifactAsk, ArtifactShown};
use nessa_agent_ports::agent_execution::sessions::{ShownArtifacts, StorageError, StorageFuture};
use nessa_artifacts::application::{ArtifactStore, ArtifactStoreError};
use nessa_conversation_core::ConversationId;

pub(crate) struct LinkedToChat {
    pub(crate) store: ArtifactStore,
    pub(crate) conversation: ConversationId,
}

impl ShownArtifacts for LinkedToChat {
    fn shown<'a>(&'a self, ask: &'a ArtifactAsk) -> StorageFuture<'a, ArtifactShown> {
        Box::pin(async move {
            let id = ask.artifact();
            let unread = |error: ArtifactStoreError| StorageError::Io(error.to_string());
            let chats = self.store.chats(id).await.map_err(unread)?;
            if !chats
                .iter()
                .any(|link| link.conversation == self.conversation)
            {
                return Ok(ArtifactShown::Removed);
            }
            let artifact = self.store.artifact(id).await.map_err(unread)?;
            Ok(
                artifact.map_or(ArtifactShown::Removed, |artifact| ArtifactShown::Listed {
                    name: artifact.name.as_str().into(),
                    media_type: artifact.newest.file.media_type().as_str().into(),
                    newest: artifact.newest.number,
                }),
            )
        })
    }
}
