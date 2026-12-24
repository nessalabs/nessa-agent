use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_contract_sessions::methods::{
    ConversationClose, ConversationCloseError, ConversationDelete, ConversationSetModel,
};
use nessa_contract_sessions::shapes::{
    ConversationCloseParams, ConversationDeleteParams, ConversationSetModelParams,
    ConversationSetModelResult,
};
use nessa_gateway_frame::testing::owner;
use nessa_gateway_frame::{Handle, Refused};
use nessa_gateway_sessions::{
    voice::application::VoiceCalls, CallDoor, ChatDoor, Opened, SessionsArea, Shut, UploadDoor,
};
use nessa_gateway_work::mcp_apps::{AppCalls, McpAppsArea, ServiceAppCalls};
use nessa_product_values::shapes::ConversationMutationResult;
use nessa_product_values::Method;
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

#[async_trait]
impl CallDoor for Door {
    async fn may_read(&self, caller: &Caller, chat: &ConversationId) -> Result<(), Shut> {
        self.0.may_read(caller, chat).await.map_err(Shut::told)
    }

    async fn may_call_about(&self, caller: &Caller, chat: &ConversationId) -> Result<(), Shut> {
        self.0
            .may_call_about(caller, chat)
            .await
            .map_err(Shut::told)
    }
}

#[async_trait]
impl UploadDoor for Door {
    async fn may_upload(&self, caller: &Caller, chat: &ConversationId) -> Result<(), Shut> {
        self.0.may_upload(caller, chat).await.map_err(Shut::told)
    }
}

fn area(state: &ProductRouteState, calls: Option<Arc<VoiceCalls>>) -> SessionsArea {
    let rules = state.conversation.permission_rules.clone();
    let door = Arc::new(Door(ChatAccess::over(state.clone())));
    SessionsArea {
        door: door.clone(),
        call_door: door.clone(),
        upload_door: door,
        calls,
        service: state.conversation.service.as_deref().cloned(),
        rules: rules.map(|rules| rules as Arc<dyn PermissionRuleCatalog>),
        issues: state
            .issues
            .as_ref()
            .and_then(|issues| issues.sources().cloned()),
        teams: state.accounts.group_admission.clone(),
        attachments: state.files.attachments.clone(),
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
        .with_areas(area(state, None).routes().join(app_calls.routes()))
}

pub(crate) fn with_calls(state: &ProductRouteState, calls: Arc<VoiceCalls>) -> ProductRouteState {
    state.clone().with_areas(area(state, Some(calls)).routes())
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
    Handle::<ConversationDelete>::handle(
        &area(state, None).upkeep(),
        &owner(session.clone()),
        params,
    )
    .await
}

pub(crate) async fn close_chat(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    chat: &str,
    request_id: &str,
) -> Result<ConversationMutationResult, Refused<ConversationCloseError>> {
    let params = ConversationCloseParams {
        conversation_id: chat.to_owned(),
        request_id: request_id.to_owned(),
    };
    Handle::<ConversationClose>::handle(
        &area(state, None).running(),
        &owner(session.clone()),
        params,
    )
    .await
}

pub(crate) async fn set_model(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    chat: &str,
    request_id: &str,
) -> Result<ConversationSetModelResult, Refused<<ConversationSetModel as Method>::Error>> {
    let params = ConversationSetModelParams {
        conversation_id: chat.to_owned(),
        request_id: request_id.to_owned(),
        model: "second-model".to_owned(),
        agent: None,
    };
    Handle::<ConversationSetModel>::handle(
        &area(state, None).running(),
        &owner(session.clone()),
        params,
    )
    .await
}
