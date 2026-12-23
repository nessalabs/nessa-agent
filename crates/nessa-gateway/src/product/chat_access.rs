use nessa_agent_domain::agent_execution::executions::SharedInitiator;
use nessa_gateway_frame::{AdmittedAs, Caller};
use nessa_protocol::product_contract::generated::ConversationErrorCode;
use nessa_session_view::domain::ConversationId;

use super::acting::ActsAs;
use super::call_access::as_owner;
use super::conversation::trace_refusal_causes;
use super::read_access::{admit_command_target, shared_use};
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
        let Some(service) = state.conversation.service.as_deref() else {
            return Err(ConversationErrorCode::ConversationsNotConfigured.as_str());
        };
        let told = |error: ConversationError| {
            trace_refusal_causes(method, &error);
            error_code(&error).as_str()
        };
        let acts_as = match caller.admitted_as() {
            AdmittedAs::Share { person } if shared_use(method).is_some() => {
                let person = SharedInitiator::new(person.as_str()).map_err(|_| "forbidden")?;
                ActsAs::through_a_share(service, chat, person)
                    .await
                    .map_err(told)?
            }
            _ => {
                as_owner(caller)?;
                ActsAs::Themselves
            }
        };
        admit_command_target(state, session, chat, when_deleted).await?;
        refuse_write(state, session, chat).await.map_err(told)?;
        Ok(acts_as.opens(ConversationCaller::signed_in(session, request_id)))
    }
}

#[cfg(test)]
#[path = "../../tests/product/chat_access.rs"]
pub(super) mod tests;
