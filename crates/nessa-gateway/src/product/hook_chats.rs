use nessa_auth::application::session::AuthenticatedSession;
use nessa_session_view::domain::ConversationId;

use super::{conversation, read_access, socket::admit_grant, state::ProductRouteState};
use crate::conversation::application::{AccessAction, ConversationError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatClosed {
    Forbidden,
    NotFound,
    NotConfigured,
    Unavailable,
}

pub struct ChatsForHooks(ProductRouteState);

impl ChatsForHooks {
    pub fn new(state: ProductRouteState) -> Self {
        Self(state)
    }

    pub async fn may_act(
        &self,
        session: &AuthenticatedSession,
        chat: &ConversationId,
    ) -> Result<(), ChatClosed> {
        let forbidden = |_| ChatClosed::Forbidden;
        let granted = admit_grant(&self.0, session, "sessions.change").await;
        granted.map_err(forbidden)?;
        let target =
            read_access::admit_command_target(&self.0, session, chat, AccessAction::Act).await;
        target.map_err(forbidden)?;
        let chats = self.0.conversation.service.as_ref();
        let chats = chats.ok_or(ChatClosed::NotConfigured)?;
        let asks = conversation::caller(session, format!("cloud-hook-check-{chat}"));
        match chats.active_execution(chat.clone(), asks).await {
            Ok(_) => Ok(()),
            Err(ConversationError::NotFound | ConversationError::Deleted) => {
                Err(ChatClosed::NotFound)
            }
            Err(
                ConversationError::Unavailable
                | ConversationError::Metadata
                | ConversationError::Storage(_),
            ) => Err(ChatClosed::Unavailable),
            Err(_) => Err(ChatClosed::Forbidden),
        }
    }
}
