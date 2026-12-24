use nessa_agent_domain::agent_execution::executions::SharedInitiator;
use nessa_gateway_frame::{AdmittedAs, Caller};
use nessa_product_values::shapes::ConversationErrorCode;
use nessa_session_view::domain::ConversationId;

use super::acting::ActsAs;
use super::method_list::ProductMethod;
use super::read_access::{admit_command_target, paired_use, shared_use};
use super::shared_chat::refuse_write;
use super::state::ProductRouteState;
use crate::conversation::application::{
    error_code, trace_refusal_causes, AccessAction, ConversationCaller, ConversationError,
};

const ANSWERED_FOR_A_GRANTED_CHAT: [&str; 4] = [
    "conversation.permissionReview",
    "conversation.questionReview",
    "conversation.receipt",
    "conversation.messageStatus",
];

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
            AdmittedAs::Grant { .. } if paired_use(method).is_some() => {
                ActsAs::through_a_grant(state, session).await
            }
            AdmittedAs::App { .. } if an_app_may(method) => ActsAs::Themselves,
            AdmittedAs::Owner => ActsAs::Themselves,
            AdmittedAs::Share { .. }
            | AdmittedAs::Grant { .. }
            | AdmittedAs::App { .. }
            | AdmittedAs::Visitor { .. } => return Err("forbidden"),
        };
        admit_command_target(state, session, chat, when_deleted).await?;
        if !ANSWERED_FOR_A_GRANTED_CHAT.contains(&method) {
            refuse_write(state, session, chat).await.map_err(told)?;
        }
        Ok(acts_as.opens(ConversationCaller::signed_in(session, request_id)))
    }
}

fn an_app_may(method: &str) -> bool {
    ProductMethod::parse(method).is_some_and(|method| method.right().is_some())
}

#[cfg(test)]
#[path = "../../tests/product/chat_access.rs"]
pub(super) mod tests;
