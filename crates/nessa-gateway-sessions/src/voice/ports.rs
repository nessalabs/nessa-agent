use async_trait::async_trait;
use nessa_conversation::application::{
    ConversationCaller, DecisionForCall, VoiceRead, VoiceReadAnswer,
};
use nessa_gateway_frame::Caller;
use nessa_session_view::domain::ConversationId;

use crate::door::Shut;

#[async_trait]
pub trait CallDoor: Send + Sync {
    async fn may_read(&self, caller: &Caller, chat: &ConversationId) -> Result<(), Shut>;

    async fn may_call_about(&self, caller: &Caller, chat: &ConversationId) -> Result<(), Shut>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecisionsUnread {
    NotConfigured,
    NotWaiting,
    NotFound,
    Unavailable,
}

#[async_trait]
pub trait WaitingDecisions: Send + Sync {
    async fn waiting(
        &self,
        by: &ConversationCaller,
    ) -> Result<Vec<DecisionForCall>, DecisionsUnread>;

    async fn chat_of(
        &self,
        by: &ConversationCaller,
        ask: &str,
    ) -> Result<ConversationId, DecisionsUnread>;

    async fn read(
        &self,
        by: &ConversationCaller,
        chat: &ConversationId,
        ask: &str,
        what: VoiceRead,
    ) -> Result<VoiceReadAnswer, DecisionsUnread>;
}
