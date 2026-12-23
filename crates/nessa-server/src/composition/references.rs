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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversation_test_support::fixture;
    use nessa_conversation::application::{ConversationLimits, RequestedConversation};
    use nessa_gateway_frame::testing::{owner, person};

    const ITS_CHAT: &str = "10000000-0000-4000-8000-000000000001";
    const NOT_ITS_CHAT: &str = "10000000-0000-4000-8000-000000000002";
    const NO_CHAT: &str = "10000000-0000-4000-8000-000000000003";

    #[tokio::test]
    async fn spec_appref_001_only_a_chat_the_caller_may_read_is_seen() {
        let (service, _, _, _) = fixture(ConversationLimits::default());
        for (chat, who) in [(ITS_CHAT, "notes"), (NOT_ITS_CHAT, "ada")] {
            let asks = ConversationCaller::signed_in(&person(who, "acme"), chat.into());
            service
                .create(
                    ConversationId::new(chat).unwrap(),
                    asks,
                    RequestedConversation::default(),
                )
                .await
                .unwrap();
        }
        let chats = ReadableChats(Some(Arc::new(service)));
        let app = owner(person("notes", "acme"));
        for (chat, seen) in [
            (ITS_CHAT, Ok(())),
            (NOT_ITS_CHAT, Err(MayNotSee::NoSuchChat)),
            (NO_CHAT, Err(MayNotSee::NoSuchChat)),
        ] {
            let chat = ConversationId::new(chat).unwrap();
            assert_eq!(chats.may_see(&app, &chat).await, seen, "{chat}");
        }
        let none = ReadableChats(None);
        let chat = ConversationId::new(ITS_CHAT).unwrap();
        assert_eq!(none.may_see(&app, &chat).await, Err(MayNotSee::Unavailable));
    }
}
