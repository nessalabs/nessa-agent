use super::*;
use async_trait::async_trait;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default)]
pub struct DisabledChatParts;

#[async_trait]
impl ChatParts for DisabledChatParts {
    async fn owner_changed(&self, _event: &OwnerChanged) -> Result<(), ChatPortError> {
        Ok(())
    }

    async fn chat_deleted(&self, _event: &ChatDeleted) -> Result<(), ChatPortError> {
        Ok(())
    }

    async fn leave_project(&self, _event: &ProjectLeft) -> Result<(), ChatPortError> {
        Ok(())
    }

    async fn owner_deleted(
        &self,
        _caller: &ChatCaller,
        _owner: &Owner,
    ) -> Result<(), ChatPortError> {
        Ok(())
    }

    async fn show_in_view(&self, _conversation: &ConversationId, _view: &mut ConversationView) {}

    fn shown_artifacts(&self, _conversation: &ConversationId) -> Option<Arc<dyn ShownArtifacts>> {
        None
    }

    async fn linked_artifacts(
        &self,
        _conversation: &ConversationId,
    ) -> Result<Vec<LinkedChatArtifact>, ChatPortError> {
        Ok(Vec::new())
    }

    async fn read_linked_artifact(
        &self,
        _conversation: &ConversationId,
        _artifact: ArtifactId,
        _version: Option<u32>,
        _max_bytes: usize,
    ) -> Result<ReadLinkedArtifact, ChatPortError> {
        Err(ChatPortError::MethodUnavailable)
    }

    async fn link_asked_artifact(
        &self,
        _conversation: &ConversationId,
        _caller: &ChatCaller,
        _artifact: ArtifactId,
    ) -> Result<(), ChatPortError> {
        Ok(())
    }

    async fn thread_held(
        &self,
        _conversation: &ConversationId,
        _artifact: ArtifactId,
        _thread: &str,
    ) -> Result<bool, ChatPortError> {
        Err(ChatPortError::MethodUnavailable)
    }

    async fn artifact_version_numbers(
        &self,
        _conversation: &ConversationId,
        _caller: &ChatCaller,
        _artifact: ArtifactId,
    ) -> Result<Vec<u32>, ChatPortError> {
        Err(ChatPortError::MethodUnavailable)
    }

    async fn revise_preflight(
        &self,
        _ask: &ChatRevise,
    ) -> Result<ChatRevisePreflight, ChatPortError> {
        Err(ChatPortError::MethodUnavailable)
    }

    async fn revise_artifact(
        &self,
        _ask: ChatRevise,
        _read_bytes: ReadHeldBytes,
    ) -> Result<ChatWritten, ChatPortError> {
        Err(ChatPortError::MethodUnavailable)
    }

    async fn save_app_artifact(
        &self,
        _save: ChatAppArtifactSave,
    ) -> Result<ChatWritten, ChatPortError> {
        Err(ChatPortError::MethodUnavailable)
    }
}
