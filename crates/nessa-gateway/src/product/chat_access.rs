use nessa_gateway_frame::Caller;
use nessa_protocol::product_contract::generated::ConversationErrorCode;
use nessa_session_view::domain::ConversationId;

use super::call_access::as_owner;
use super::conversation::trace_refusal_causes;
use super::read_access::admit_command_target;
use super::shared_chat::refuse_write;
use super::state::ProductRouteState;
use crate::conversation::application::{error_code, AccessAction, ConversationCaller};

pub struct ChatAccess(ProductRouteState);

impl ChatAccess {
    pub fn over(state: ProductRouteState) -> Self {
        Self(state)
    }

    pub(super) fn state(&self) -> &ProductRouteState {
        &self.0
    }

    pub async fn open(
        &self,
        method: &'static str,
        caller: &Caller,
        chat: &ConversationId,
        request_id: String,
        when_deleted: AccessAction,
    ) -> Result<ConversationCaller, &'static str> {
        let state = self.state();
        let session = caller.session();
        if state.conversation.service.is_none() {
            return Err(ConversationErrorCode::ConversationsNotConfigured.as_str());
        }
        as_owner(caller)?;
        admit_command_target(state, session, chat, when_deleted).await?;
        refuse_write(state, session, chat).await.map_err(|error| {
            trace_refusal_causes(method, &error);
            error_code(&error).as_str()
        })?;
        Ok(ConversationCaller::signed_in(session, request_id))
    }
}

#[cfg(test)]
#[path = "../../tests/product/chat_access.rs"]
pub(super) mod tests;
