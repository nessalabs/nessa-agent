use std::sync::Arc;

use async_trait::async_trait;
use nessa_conversation::application::{ConversationCaller, ConversationError, ConversationService};
use nessa_gateway_desk::{MayNotSee, SeesChats};
use nessa_gateway_frame::Caller;
use nessa_session_view::domain::ConversationId;

pub(super) struct ReadableChats(pub(super) Option<Arc<ConversationService>>);

#[async_trait]
impl SeesChats for ReadableChats {
    async fn may_see(&self, caller: &Caller, chat: &ConversationId) -> Result<(), MayNotSee> {
        let chats = self.0.as_ref().ok_or(MayNotSee::Unavailable)?;
        let asks = ConversationCaller::signed_in(caller.session(), "reference-open".into());
        chats
            .authorize_events(chat, &asks)
            .await
            .map_err(|error| match error {
                ConversationError::NotFound | ConversationError::Deleted => MayNotSee::NoSuchChat,
                _ => MayNotSee::Unavailable,
            })
    }
}
