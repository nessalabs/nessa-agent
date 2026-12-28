use std::sync::Arc;

use async_trait::async_trait;
use nessa_artifacts::application::Arranged;
use nessa_chat_artifacts::{ChatArtifacts, FoldersPage, LibraryChange};
use nessa_chat_ports::{ChatCaller, ChatPortError};
use nessa_conversation::application::ConversationCaller;
use nessa_conversation::domain::ChannelId;

use super::{Library, LibraryRule, NotArranged, Unread};

pub struct ServiceLibrary(pub Arc<ChatArtifacts>);

fn not_arranged(error: &ChatPortError) -> NotArranged {
    NotArranged::Refused(match error {
        ChatPortError::LibraryFolderNotFound => LibraryRule::FolderNotFound,
        ChatPortError::LibraryFolderLoop => LibraryRule::Cycle,
        ChatPortError::LibraryFull => LibraryRule::Full,
        ChatPortError::LibraryOtherOwner => LibraryRule::OtherOwner,
        ChatPortError::LibraryKindChanged => LibraryRule::KindChanged,
        ChatPortError::ProjectNotFound => LibraryRule::ProjectNotFound,
        ChatPortError::StaleVersion => LibraryRule::NameMoved,
        ChatPortError::IdempotencyConflict => LibraryRule::RequestReused,
        ChatPortError::InvalidInput => LibraryRule::Malformed,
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
        let reader = ChatCaller::from(&reader);
        self.0
            .library_folders(
                &reader,
                project.as_ref().map(ChannelId::as_str),
                after,
                limit,
            )
            .await
            .map_err(|_| Unread)
    }

    async fn arrange(
        &self,
        by: ConversationCaller,
        change: LibraryChange,
    ) -> Result<Arranged, NotArranged> {
        let by = ChatCaller::from(&by);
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
        for (error, rule) in [
            (
                ChatPortError::LibraryFolderNotFound,
                LibraryRule::FolderNotFound,
            ),
            (ChatPortError::LibraryFolderLoop, LibraryRule::Cycle),
            (ChatPortError::LibraryFull, LibraryRule::Full),
            (ChatPortError::LibraryOtherOwner, LibraryRule::OtherOwner),
            (ChatPortError::LibraryKindChanged, LibraryRule::KindChanged),
        ] {
            assert_eq!(not_arranged(&error), NotArranged::Refused(rule));
        }
    }
}
