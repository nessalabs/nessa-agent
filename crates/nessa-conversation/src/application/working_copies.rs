use super::{ConversationError, EnvironmentFuture};
use nessa_conversation_core::ConversationId;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Base {
    pub branch: String,
    pub own_copy: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskForBase {
    pub chat: ConversationId,
    pub folder: Option<PathBuf>,
    pub base: Option<Base>,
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

pub trait WorkingCopies: Send + Sync {
    fn start(&self, ask: AskForBase) -> EnvironmentFuture<'_, Result<(), BaseRefused>>;
    fn keeps(&self, chat: &ConversationId) -> Result<bool, ConversationError>;
    fn folder(&self, chat: &ConversationId) -> Result<Option<PathBuf>, ConversationError>;
}
