use std::sync::Arc;

use async_trait::async_trait;
use nessa_agent_ports::agent_execution::sessions::{ArtifactId, ArtifactName};
use nessa_artifacts::application::{Arranged, Artifact};
use nessa_artifacts::domain::Place;
use nessa_chat_artifacts::{
    ArtifactChatsPage, ArtifactReach, ChatArtifacts, LibraryAsk, LibraryChange, LibraryPage,
};
use nessa_chat_ports::{ChatCaller, ChatPortError};
use nessa_conversation::application::ConversationCaller;
use nessa_session_view::domain::ConversationId;

use super::{ArtifactRule, Artifacts, Failed};

pub struct ServiceArtifacts(pub Arc<ChatArtifacts>);

fn failed(error: ChatPortError) -> Failed {
    Failed::Refused(match error {
        ChatPortError::ArtifactNotFound => ArtifactRule::ArtifactNotFound,
        ChatPortError::NotFound | ChatPortError::Deleted => ArtifactRule::ChatNotFound,
        ChatPortError::ProjectNotFound => ArtifactRule::ProjectNotFound,
        ChatPortError::StaleVersion => ArtifactRule::NameMoved,
        ChatPortError::LibraryFolderNotFound => ArtifactRule::FolderNotFound,
        ChatPortError::LibraryOtherOwner => ArtifactRule::OtherOwner,
        ChatPortError::LibraryKindChanged => ArtifactRule::KindChanged,
        ChatPortError::Quota => ArtifactRule::StorageFull,
        ChatPortError::OutputsFull => ArtifactRule::LinksFull,
        ChatPortError::IdempotencyConflict => ArtifactRule::RequestReused,
        ChatPortError::MethodUnavailable => ArtifactRule::NoneKept,
        ChatPortError::InvalidInput => ArtifactRule::Malformed,
        _ => return Failed::Lost,
    })
}

#[async_trait]
impl Artifacts for ServiceArtifacts {
    async fn library(
        &self,
        reader: ConversationCaller,
        ask: LibraryAsk,
    ) -> Result<LibraryPage, Failed> {
        let reader = ChatCaller::from(&reader);
        self.0.artifact_library(&reader, ask).await.map_err(failed)
    }

    async fn opened(
        &self,
        reader: ConversationCaller,
        reach: ArtifactReach,
        artifact: ArtifactId,
    ) -> Result<bool, Failed> {
        let reader = ChatCaller::from(&reader);
        self.0
            .artifact_opened(&reader, &reach, &artifact)
            .await
            .map_err(failed)
    }

    async fn chats(
        &self,
        reader: ConversationCaller,
        artifact: ArtifactId,
        after: Option<ConversationId>,
    ) -> Result<ArtifactChatsPage, Failed> {
        let reader = ChatCaller::from(&reader);
        self.0
            .artifact_chats(&reader, artifact, after)
            .await
            .map_err(failed)
    }

    async fn create(
        &self,
        by: ConversationCaller,
        name: ArtifactName,
        place: Place,
    ) -> Result<Artifact, Failed> {
        let by = ChatCaller::from(&by);
        self.0
            .create_artifact(by, name, place)
            .await
            .map_err(failed)
    }

    async fn arrange(
        &self,
        by: ConversationCaller,
        change: LibraryChange,
    ) -> Result<Arranged, Failed> {
        let by = ChatCaller::from(&by);
        self.0.change_library(by, change).await.map_err(failed)
    }

    async fn delete(&self, by: ConversationCaller, artifact: ArtifactId) -> Result<(), Failed> {
        let by = ChatCaller::from(&by);
        self.0.delete_artifact(by, artifact).await.map_err(failed)
    }

    async fn link(
        &self,
        by: ConversationCaller,
        artifact: ArtifactId,
        chat: ConversationId,
    ) -> Result<bool, Failed> {
        let by = ChatCaller::from(&by);
        self.0
            .link_artifact(by, artifact, chat)
            .await
            .map_err(failed)
    }

    async fn unlink(
        &self,
        by: ConversationCaller,
        artifact: ArtifactId,
        chat: ConversationId,
    ) -> Result<bool, Failed> {
        let by = ChatCaller::from(&by);
        self.0
            .unlink_artifact(by, artifact, chat)
            .await
            .map_err(failed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_workarea_022_each_refusal_of_the_service_is_one_rule() {
        for (error, rule) in [
            (
                ChatPortError::ArtifactNotFound,
                ArtifactRule::ArtifactNotFound,
            ),
            (ChatPortError::NotFound, ArtifactRule::ChatNotFound),
            (ChatPortError::Deleted, ArtifactRule::ChatNotFound),
            (
                ChatPortError::ProjectNotFound,
                ArtifactRule::ProjectNotFound,
            ),
            (ChatPortError::StaleVersion, ArtifactRule::NameMoved),
            (
                ChatPortError::LibraryFolderNotFound,
                ArtifactRule::FolderNotFound,
            ),
            (
                ChatPortError::LibraryOtherOwner,
                ArtifactRule::OtherOwner,
            ),
            (
                ChatPortError::LibraryKindChanged,
                ArtifactRule::KindChanged,
            ),
            (ChatPortError::Quota, ArtifactRule::StorageFull),
            (ChatPortError::OutputsFull, ArtifactRule::LinksFull),
            (
                ChatPortError::IdempotencyConflict,
                ArtifactRule::RequestReused,
            ),
            (ChatPortError::MethodUnavailable, ArtifactRule::NoneKept),
            (ChatPortError::InvalidInput, ArtifactRule::Malformed),
        ] {
            assert_eq!(failed(error), Failed::Refused(rule));
        }
        for lost in [ChatPortError::Unavailable, ChatPortError::Storage("io".into())] {
            assert_eq!(failed(lost), Failed::Lost);
        }
    }
}
