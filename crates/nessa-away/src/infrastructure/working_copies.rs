use crate::application::{AskForStart, NotStarted, OwnCopies, StartsFrom};
use nessa_conversation::application::{
    AskForBase, BaseRefused, ConversationError, EnvironmentFuture, WorkingCopies,
};
use nessa_conversation_core::ConversationId;
use std::{path::PathBuf, sync::Arc};

pub struct ChatWorkingCopies(pub Arc<OwnCopies>);

impl WorkingCopies for ChatWorkingCopies {
    fn start(&self, ask: AskForBase) -> EnvironmentFuture<'_, Result<(), BaseRefused>> {
        Box::pin(async move {
            let chat = ask.chat.to_string();
            let asked = AskForStart {
                chat: chat.clone(),
                folder: ask.folder,
                base: ask.base.map(|base| StartsFrom {
                    branch: base.branch,
                    own_copy: base.own_copy,
                }),
                who: ask.initiator,
            };
            self.0.start(asked).await.map_err(|why| match why {
                NotStarted::NotARepository => BaseRefused::NotARepository,
                NotStarted::BranchNotFound => BaseRefused::BranchNotFound,
                NotStarted::FolderOnOtherBranch => BaseRefused::FolderOnOtherBranch,
                NotStarted::Failed(error) => {
                    tracing::warn!(%error, chat, "a chat can't start where it was asked to");
                    BaseRefused::NotMade
                }
                NotStarted::LeftBehind(error) => {
                    tracing::warn!(%error, chat, "a chat's own copy failed and is not gone yet");
                    BaseRefused::LeftBehind
                }
            })
        })
    }

    fn keeps(&self, chat: &ConversationId) -> Result<bool, ConversationError> {
        self.0.keeps(&chat.to_string()).map_err(|error| {
            tracing::warn!(%error, %chat, "a chat's own copy can't be read");
            ConversationError::PlacementUnreadable
        })
    }

    fn folder(&self, chat: &ConversationId) -> Result<Option<PathBuf>, ConversationError> {
        self.0.folder(&chat.to_string()).map_err(|error| {
            tracing::warn!(%error, %chat, "a chat's own copy can't be read");
            ConversationError::PlacementUnreadable
        })
    }
}
