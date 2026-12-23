use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_contract_sessions::methods::ConversationDelete;
use nessa_contract_sessions::shapes::ConversationDeleteParams;
use nessa_gateway_frame::testing::owner;
use nessa_gateway_frame::{Handle, Refused};
use nessa_gateway_sessions::{ChatDoor, Opened, SessionsArea, Shut};
use nessa_gateway_work::mcp_apps::{AppCalls, McpAppsArea, ServiceAppCalls};
use nessa_product_values::shapes::ConversationMutationResult;
use nessa_product_values::UnlistedCode;

use super::*;
use crate::conversation::application::PermissionRuleCatalog;

struct Door(ChatAccess);

#[async_trait]
impl ChatDoor for Door {
    async fn open(
        &self,
        method: &'static str,
        caller: &Caller,
        chat: ConversationId,
        request_id: String,
        when_deleted: AccessAction,
    ) -> Result<Opened, Shut> {
        match self
            .0
            .open(method, caller, &chat, request_id, when_deleted)
            .await
        {
            Ok(acting) => Ok(Opened { chat, acting }),
            Err(code) => Err(Shut::told(code)),
        }
    }
}

fn area(state: &ProductRouteState) -> SessionsArea {
    let rules = state.conversation.permission_rules.clone();
    SessionsArea {
        door: Arc::new(Door(ChatAccess::over(state.clone()))),
        service: state.conversation.service.as_deref().cloned(),
        rules: rules.map(|rules| rules as Arc<dyn PermissionRuleCatalog>),
        access: state.access.clone(),
        clock: state.clock.clone(),
    }
}

pub(crate) fn with_sessions_area(state: &ProductRouteState) -> ProductRouteState {
    let state = &crate::product::issue_access::tests::with_issues_area(state.clone());
    if !state.methods_not_set_up().contains(&"conversation.rename") {
        return state.clone();
    }
    let app_calls = McpAppsArea {
        calls: state
            .conversation
            .service
            .clone()
            .map(|service| Arc::new(ServiceAppCalls(service)) as Arc<dyn AppCalls>),
    };
    state
        .clone()
        .with_areas(area(state).routes().join(app_calls.routes()))
}

pub(crate) async fn delete_chat(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    chat: &str,
    request_id: &str,
) -> Result<ConversationMutationResult, Refused<UnlistedCode>> {
    let params = ConversationDeleteParams {
        conversation_id: chat.to_owned(),
        request_id: request_id.to_owned(),
        delete_artifacts: None,
    };
    Handle::<ConversationDelete>::handle(&area(state).upkeep(), &owner(session.clone()), params)
        .await
}
