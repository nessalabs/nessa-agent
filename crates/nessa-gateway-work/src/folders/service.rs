use async_trait::async_trait;
use nessa_artifacts::application::Arranged;
use nessa_conversation::application::{
    ConversationCaller, ConversationError, ConversationService, FoldersPage, LibraryChange,
    LibraryRefusal,
};
use nessa_conversation::domain::ChannelId;

use super::{Library, LibraryRule, NotArranged, Unread};

pub struct ServiceLibrary(pub ConversationService);

fn not_arranged(error: &ConversationError) -> NotArranged {
    NotArranged::Refused(match error {
        ConversationError::Library(LibraryRefusal::FolderNotFound) => LibraryRule::FolderNotFound,
        ConversationError::Library(LibraryRefusal::FolderLoop) => LibraryRule::Cycle,
        ConversationError::Library(LibraryRefusal::Full) => LibraryRule::Full,
        ConversationError::Library(LibraryRefusal::OtherOwner) => LibraryRule::OtherOwner,
        ConversationError::ChannelNotFound => LibraryRule::ProjectNotFound,
        ConversationError::StaleVersion => LibraryRule::NameMoved,
        ConversationError::IdempotencyConflict => LibraryRule::RequestReused,
        ConversationError::InvalidInput => LibraryRule::Malformed,
        _ => return NotArranged::Lost,
    })
}

#[async_trait]
impl Library for ServiceLibrary {
    async fn folders(
        &self,
        reader: ConversationCaller,
        project: Option<ChannelId>,
        after: u64,
        limit: usize,
    ) -> Result<FoldersPage, Unread> {
        self.0
            .library_folders(&reader, project, after, limit)
            .await
            .map_err(|_| Unread)
    }

    async fn arrange(
        &self,
        by: ConversationCaller,
        change: LibraryChange,
    ) -> Result<Arranged, NotArranged> {
        self.0
            .change_library(by, change)
            .await
            .map_err(|error| not_arranged(&error))
    }
}
