use super::{background_tasks::BackgroundRunner, ChatSetups, ConversationError, EnvironmentFuture};
use crate::domain::{BranchWords, ChatDatabases, MissingDatabase};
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
    pub combining: bool,
    pub unsolved: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkInCopy {
    pub into: String,
    pub can_add: bool,
    pub can_undo: bool,
    pub still_open: Option<StillOpen>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskedTurn {
    pub asked_in: ConversationId,
    pub turn: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StillOpen {
    pub asked: AskedTurn,
    pub marked: Vec<String>,
    pub bare: Vec<String>,
    pub needs_press: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AsksToCombine {
    pub turn: String,
    pub work: String,
    pub target: String,
    pub into: String,
    pub marked: Vec<String>,
    pub bare: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorkCarried {
    Is(WorkOutcome),
    Asks(AsksToCombine),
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
    pub asked_in: ConversationId,
    pub over: Option<String>,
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
    Combining(Vec<String>),
    OpenEdits(Vec<String>),
    BranchGone,
    BranchInUse,
    BranchMoving,
    ProjectUnfinished,
    BeingSetUp,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskToSetBack {
    pub chat: ConversationId,
    pub path: String,
    pub may_replace: bool,
    pub request: String,
    pub initiator: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatabaseOutcome {
    Done,
    NoCopy,
    ThereNow,
    BeingSetUp,
    Missing(MissingDatabase),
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
    ) -> EnvironmentFuture<'_, Result<Option<WorkInCopy>, ConversationError>>;
    fn change_work(
        &self,
        ask: AskForWork,
    ) -> EnvironmentFuture<'_, Result<WorkCarried, ConversationError>>;
    fn asked_to_combine(
        &self,
        chat: &ConversationId,
    ) -> Result<Option<AskedTurn>, ConversationError>;
    fn person_wrote(
        &self,
        chat: ConversationId,
        turn: AskedTurn,
    ) -> EnvironmentFuture<'_, Result<(), ConversationError>>;
    fn add_combined(
        &self,
        chat: ConversationId,
        over: String,
    ) -> EnvironmentFuture<'_, Result<WorkOutcome, ConversationError>>;
    fn databases(&self, _: &ConversationId) -> Result<Option<ChatDatabases>, ConversationError> {
        Ok(None)
    }
    fn set_database_back(
        &self,
        _: AskToSetBack,
    ) -> EnvironmentFuture<'_, Result<DatabaseOutcome, ConversationError>> {
        Box::pin(async { Ok(DatabaseOutcome::NoCopy) })
    }
    fn set_back_before(
        &self,
        _: &AskToSetBack,
    ) -> Result<Option<DatabaseOutcome>, ConversationError> {
        Ok(None)
    }
    fn setups(&self) -> Option<&dyn ChatSetups> {
        None
    }
    fn runs_with(&self, _: Arc<dyn BackgroundRunner>) {}
}
