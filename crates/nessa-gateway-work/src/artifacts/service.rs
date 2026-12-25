use std::sync::Arc;

use async_trait::async_trait;
use nessa_agent_ports::agent_execution::sessions::{ArtifactId, ArtifactName};
use nessa_artifacts::application::{Arranged, Artifact};
use nessa_artifacts::domain::Place;
use nessa_conversation::application::{
    ArtifactChatsPage, ArtifactReach, ConversationCaller, ConversationError, ConversationService,
    LibraryAsk, LibraryChange, LibraryPage, LibraryRefusal,
};
use nessa_session_view::domain::ConversationId;

use super::{ArtifactRule, Artifacts, Failed};

pub struct ServiceArtifacts(pub Arc<ConversationService>);

fn failed(error: ConversationError) -> Failed {
    Failed::Refused(match error {
        ConversationError::ArtifactNotFound => ArtifactRule::ArtifactNotFound,
        ConversationError::NotFound | ConversationError::Deleted => ArtifactRule::ChatNotFound,
        ConversationError::ChannelNotFound => ArtifactRule::ProjectNotFound,
        ConversationError::StaleVersion => ArtifactRule::NameMoved,
        ConversationError::Library(LibraryRefusal::FolderNotFound) => ArtifactRule::FolderNotFound,
        ConversationError::Library(LibraryRefusal::OtherOwner) => ArtifactRule::OtherOwner,
        ConversationError::Library(LibraryRefusal::KindChanged) => ArtifactRule::KindChanged,
        ConversationError::Quota => ArtifactRule::StorageFull,
        ConversationError::OutputsFull => ArtifactRule::LinksFull,
        ConversationError::IdempotencyConflict => ArtifactRule::RequestReused,
        ConversationError::MethodUnavailable => ArtifactRule::NoneKept,
        ConversationError::InvalidInput => ArtifactRule::Malformed,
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
        self.0.artifact_library(&reader, ask).await.map_err(failed)
    }

    async fn opened(
        &self,
        reader: ConversationCaller,
        reach: ArtifactReach,
        artifact: ArtifactId,
    ) -> Result<bool, Failed> {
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
        self.0.change_library(by, change).await.map_err(failed)
    }

    async fn delete(&self, by: ConversationCaller, artifact: ArtifactId) -> Result<(), Failed> {
        self.0.delete_artifact(by, artifact).await.map_err(failed)
    }

    async fn link(
        &self,
        by: ConversationCaller,
        artifact: ArtifactId,
        chat: ConversationId,
    ) -> Result<bool, Failed> {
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
                ConversationError::ArtifactNotFound,
                ArtifactRule::ArtifactNotFound,
            ),
            (ConversationError::NotFound, ArtifactRule::ChatNotFound),
            (ConversationError::Deleted, ArtifactRule::ChatNotFound),
            (
                ConversationError::ChannelNotFound,
                ArtifactRule::ProjectNotFound,
            ),
            (ConversationError::StaleVersion, ArtifactRule::NameMoved),
            (
                ConversationError::Library(LibraryRefusal::FolderNotFound),
                ArtifactRule::FolderNotFound,
            ),
            (
                ConversationError::Library(LibraryRefusal::OtherOwner),
                ArtifactRule::OtherOwner,
            ),
            (
                ConversationError::Library(LibraryRefusal::KindChanged),
                ArtifactRule::KindChanged,
            ),
            (ConversationError::Quota, ArtifactRule::StorageFull),
            (ConversationError::OutputsFull, ArtifactRule::LinksFull),
            (
                ConversationError::IdempotencyConflict,
                ArtifactRule::RequestReused,
            ),
            (ConversationError::MethodUnavailable, ArtifactRule::NoneKept),
            (ConversationError::InvalidInput, ArtifactRule::Malformed),
        ] {
            assert_eq!(failed(error), Failed::Refused(rule));
        }
        for lost in [ConversationError::Unavailable, ConversationError::Metadata] {
            assert_eq!(failed(lost), Failed::Lost);
        }
    }
}
