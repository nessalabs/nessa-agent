use super::{background_tasks::BackgroundRunner, ChatSetups, ConversationError, EnvironmentFuture};
use crate::domain::BranchWords;
use nessa_conversation_core::ConversationId;
use std::{path::PathBuf, sync::Arc};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Base {
    Branch { branch: String, own_copy: bool },
    ByItself,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskForBase {
    pub chat: ConversationId,
    pub folder: Option<PathBuf>,
    pub base: Option<Base>,
    pub about: Option<BranchWords>,
    pub initiator: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BaseRefused {
    NotARepository,
    BranchNotFound,
    FolderOnOtherBranch,
    NotMade,
    LeftBehind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkStanding {
    pub into: String,
    pub can_add: bool,
    pub can_undo: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkStart {
    pub branch: String,
    pub base: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkChange {
    Add,
    Undo,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskForWork {
    pub chat: ConversationId,
    pub change: WorkChange,
    pub initiator: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorkOutcome {
    Done,
    NothingNew,
    NothingToUndo,
    NoWorktree,
    OtherRepository,
    WorktreeUnfinished,
    WorktreeUnreadable,
    WorktreeOnOtherBranch,
    Conflict(Vec<String>),
    OpenEdits(Vec<String>),
    BranchGone,
    BranchInUse,
    BranchMoving,
    ProjectUnfinished,
    BeingSetUp,
}

pub trait WorkingCopies: Send + Sync {
    fn start(&self, ask: AskForBase) -> EnvironmentFuture<'_, Result<(), BaseRefused>>;
    fn keeps(&self, chat: &ConversationId) -> Result<bool, ConversationError>;
    fn folder(&self, chat: &ConversationId) -> Result<Option<PathBuf>, ConversationError>;
    fn start_of_work(
        &self,
        chat: ConversationId,
    ) -> EnvironmentFuture<'_, Result<Option<WorkStart>, ConversationError>>;
    fn work(
        &self,
        chat: ConversationId,
    ) -> EnvironmentFuture<'_, Result<Option<WorkStanding>, ConversationError>>;
    fn change_work(
        &self,
        ask: AskForWork,
    ) -> EnvironmentFuture<'_, Result<WorkOutcome, ConversationError>>;
    fn setups(&self) -> Option<&dyn ChatSetups> {
        None
    }
    fn runs_with(&self, _: Arc<dyn BackgroundRunner>) {}
}
