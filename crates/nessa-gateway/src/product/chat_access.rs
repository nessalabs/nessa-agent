use nessa_gateway_frame::{AdmittedAs, Caller};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_protocol::product_contract::generated::ConversationErrorCode;

use super::conversation::trace_refusal_causes;
use super::read_access::admit_command_target;
use super::shared_chat::refuse_write;
use super::state::ProductRouteState;
use crate::conversation::application::{
    error_code, AccessAction, ConversationCaller, ConversationError,
};

pub struct ChatAccess(ProductRouteState);

impl ChatAccess {
    pub fn over(state: ProductRouteState) -> Self {
        Self(state)
    }

    pub async fn open(
        &self,
        caller: &Caller,
        chat: &ConversationId,
        request_id: String,
        when_deleted: AccessAction,
    ) -> Result<ConversationCaller, &'static str> {
        let state = &self.0;
        let session = caller.session();
        if state.conversation.service.is_none() {
            return Err(ConversationErrorCode::ConversationsNotConfigured.as_str());
        }
        if *caller.admitted_as() != AdmittedAs::Owner {
            return Err("forbidden");
        }
        admit_command_target(state, session, chat, when_deleted).await?;
        refuse_write(state, session, chat).await.map_err(told)?;
        Ok(ConversationCaller::signed_in(session, request_id))
    }
}

fn told(error: ConversationError) -> &'static str {
    trace_refusal_causes("a change to a chat", &error);
    error_code(&error).as_str()
}

#[cfg(test)]
#[path = "../../tests/product/chat_access.rs"]
pub(super) mod tests;
