use super::{ConversationError, EnvironmentFuture};
use crate::domain::ChatSetup;
use nessa_conversation_core::ConversationId;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupAnswerAsk {
    pub chat: ConversationId,
    pub commands: Vec<String>,
    pub allows: bool,
    pub initiator: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupOutcome {
    Done,
    NothingToAsk,
    OtherCommands,
    NotFailed,
    TurnedOff,
}

pub trait ChatSetups: Send + Sync {
    fn stands(&self, chat: &ConversationId) -> Result<Option<ChatSetup>, ConversationError>;
    fn wait(
        &self,
        chat: ConversationId,
        longest: Duration,
    ) -> EnvironmentFuture<'_, Result<Option<ChatSetup>, ConversationError>>;
    fn answer(
        &self,
        ask: SetupAnswerAsk,
    ) -> EnvironmentFuture<'_, Result<SetupOutcome, ConversationError>>;
    fn try_again(
        &self,
        chat: ConversationId,
        initiator: String,
    ) -> EnvironmentFuture<'_, Result<SetupOutcome, ConversationError>>;
    fn close(
        &self,
        chat: ConversationId,
        initiator: String,
    ) -> EnvironmentFuture<'_, Result<SetupOutcome, ConversationError>>;
}
