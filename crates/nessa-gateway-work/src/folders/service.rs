use std::sync::Arc;

use async_trait::async_trait;
use nessa_artifacts::application::Arranged;
use nessa_conversation::application::{
    ConversationCaller, ConversationError, ConversationService, FoldersPage, LibraryChange,
    LibraryRefusal,
};
use nessa_conversation::domain::ChannelId;

use super::{Library, LibraryRule, NotArranged, Unread};

pub struct ServiceLibrary(pub Arc<ConversationService>);

fn rule(refusal: &LibraryRefusal) -> LibraryRule {
    match refusal {
        LibraryRefusal::FolderNotFound => LibraryRule::FolderNotFound,
        LibraryRefusal::FolderLoop => LibraryRule::Cycle,
        LibraryRefusal::Full => LibraryRule::Full,
        LibraryRefusal::OtherOwner => LibraryRule::OtherOwner,
        LibraryRefusal::KindChanged => LibraryRule::KindChanged,
    }
}

fn not_arranged(error: &ConversationError) -> NotArranged {
    NotArranged::Refused(match error {
        ConversationError::Library(refusal) => rule(refusal),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_workarea_005_each_refusal_of_the_service_is_one_rule() {
        for (refusal, rule) in [
            (LibraryRefusal::FolderNotFound, LibraryRule::FolderNotFound),
            (LibraryRefusal::FolderLoop, LibraryRule::Cycle),
            (LibraryRefusal::Full, LibraryRule::Full),
            (LibraryRefusal::OtherOwner, LibraryRule::OtherOwner),
            (LibraryRefusal::KindChanged, LibraryRule::KindChanged),
        ] {
            assert_eq!(
                not_arranged(&ConversationError::Library(refusal)),
                NotArranged::Refused(rule)
            );
        }
    }
}
