use crate::application::{
    AskForStart, HeldWork, NotDone, NotStarted, OwnCopies, StartsFrom, WorkDone,
};
use nessa_conversation::application::{
    AskForBase, AskForWork, Base, BaseRefused, ConversationError, EnvironmentFuture, WorkChange,
    WorkOutcome, WorkStanding, WorkStart, WorkingCopies,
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
                base: ask.base.map(|base| match base {
                    Base::Branch { branch, own_copy } => StartsFrom::Branch { branch, own_copy },
                    Base::ByItself => StartsFrom::ByItself,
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

    fn start_of_work(
        &self,
        chat: ConversationId,
    ) -> EnvironmentFuture<'_, Result<Option<WorkStart>, ConversationError>> {
        Box::pin(async move {
            let start = self.0.start_of_work(&chat.to_string()).await;
            let start = start.map_err(|error| {
                tracing::warn!(%error, %chat, "where a chat's changes start can't be read");
                ConversationError::Unavailable
            })?;
            Ok(start.map(|start| WorkStart {
                branch: start.branch,
                base: start.base,
            }))
        })
    }

    fn work(
        &self,
        chat: ConversationId,
    ) -> EnvironmentFuture<'_, Result<Option<WorkStanding>, ConversationError>> {
        Box::pin(async move {
            let stands = self.0.work(&chat.to_string()).await.map_err(|error| {
                tracing::warn!(%error, %chat, "where a chat's work stands can't be read");
                ConversationError::Unavailable
            })?;
            Ok(stands.map(|stands| WorkStanding {
                into: stands.into,
                can_add: stands.can_add,
                can_undo: stands.can_undo,
            }))
        })
    }

    fn change_work(
        &self,
        ask: AskForWork,
    ) -> EnvironmentFuture<'_, Result<WorkOutcome, ConversationError>> {
        Box::pin(async move {
            let chat = ask.chat.to_string();
            let done = match ask.change {
                WorkChange::Add => self.0.add_work(&chat, &ask.initiator).await,
                WorkChange::Undo => self.0.undo_work(&chat, &ask.initiator).await,
            };
            Ok(match done {
                Ok(WorkDone::Done) => WorkOutcome::Done,
                Ok(WorkDone::NothingNew) => WorkOutcome::NothingNew,
                Err(NotDone::NothingToUndo) => WorkOutcome::NothingToUndo,
                Err(NotDone::NoCopy) => WorkOutcome::NoWorktree,
                Err(NotDone::NotWhole(held)) => match held {
                    HeldWork::OtherRepository => WorkOutcome::OtherRepository,
                    HeldWork::GitAtWork => WorkOutcome::WorktreeUnfinished,
                    HeldWork::NoCommit | HeldWork::NoBranch | HeldWork::NotWhole => {
                        WorkOutcome::WorktreeUnreadable
                    }
                },
                Err(NotDone::OnOtherBranch) => WorkOutcome::WorktreeOnOtherBranch,
                Err(NotDone::Conflict(files)) => WorkOutcome::Conflict(files),
                Err(NotDone::InTheWay(files)) => WorkOutcome::OpenEdits(files),
                Err(NotDone::TargetGone) => WorkOutcome::BranchGone,
                Err(NotDone::TargetElsewhere) => WorkOutcome::BranchInUse,
                Err(NotDone::TargetMoves) => WorkOutcome::BranchMoving,
                Err(NotDone::TargetAtWork) => WorkOutcome::ProjectUnfinished,
                Err(NotDone::Failed(error) | NotDone::Unrecorded(error)) => {
                    tracing::warn!(%error, chat, "a chat's work was not carried through");
                    return Err(ConversationError::Unavailable);
                }
            })
        })
    }
}
