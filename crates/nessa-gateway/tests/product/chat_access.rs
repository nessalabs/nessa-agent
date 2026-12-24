use std::sync::Arc;

use async_trait::async_trait;
use nessa_agent_domain::agent_execution::executions::Initiation;
use nessa_agent_ports::agent_execution::executions::AdmissionNotice;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_contract_sessions::methods::names;
use nessa_contract_sessions::methods::{
    ConversationClose, ConversationCloseError, ConversationDelete, ConversationSetModel,
};
use nessa_contract_sessions::shapes::{
    ConversationCloseParams, ConversationDeleteParams, ConversationSetModelParams,
    ConversationSetModelResult,
};
use nessa_contract_sessions::shapes::{
    ConversationListResult, ConversationObserveCursor, ConversationObserveResult, ConversationView,
    ConversationWebhookCursorResult, ConversationWebhookResetResult,
};
use nessa_gateway_frame::testing::owner;
use nessa_gateway_frame::{Allowed, Gate, Handle, NotAdmitted, Refused};
use nessa_gateway_sessions::{
    voice::application::VoiceCalls, Between, CallDoor, ChatDoor, ChatViews, Followed, NotPlaced,
    Opened, PhoneDoor, ReplyTimes, SessionsArea, Shut, Unread, UploadDoor, WebhookPlaces,
};
use nessa_gateway_work::mcp_apps::{AppCalls, McpAppsArea, ServiceAppCalls};
use nessa_product_values::shapes::ConversationErrorCode;
use nessa_product_values::shapes::ConversationMutationResult;
use nessa_product_values::Method;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_session_view::domain::ConversationApprovalMode;
use nessa_session_view::view::ConversationEarlier;

use super::*;
use crate::conversation::application::PermissionRuleCatalog;
use crate::product::areas::{admitted_as, answer_in_a_lane, standing_of, Journaled};
use crate::product::{NotRead, WebhookRefused};
use uuid::Uuid;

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

    async fn may_read(&self, caller: &Caller, chat: &ConversationId) -> Result<(), Shut> {
        self.0.reads(caller, chat).await.map_err(Shut::told)
    }
}

#[async_trait]
impl PhoneDoor for Door {
    async fn may_start_in(
        &self,
        caller: &Caller,
        asked: Option<ConversationApprovalMode>,
        otherwise: ConversationApprovalMode,
    ) -> Result<(), Shut> {
        self.0
            .may_start_in(caller, asked, otherwise)
            .await
            .map_err(Shut::told)
    }

    async fn may_link_files(&self, caller: &Caller, files: usize) -> Result<(), Shut> {
        self.0
            .may_link_files(caller, files)
            .await
            .map_err(Shut::told)
    }

    async fn may_remember(&self, caller: &Caller) -> Result<(), Shut> {
        self.0.may_remember(caller).await.map_err(Shut::told)
    }
}

fn unread(method: &'static str) -> impl FnOnce(NotRead) -> Unread {
    move |not_read| match not_read {
        NotRead::Refused(code) => Unread::Shut(Shut::told(code)),
        NotRead::Failed(error) => Unread::failed(method, error),
    }
}

#[async_trait]
impl ChatViews for Door {
    async fn may_watch(&self, caller: &Caller, chat: &ConversationId) -> Result<(), Shut> {
        self.0.may_watch(caller, chat).await.map_err(Shut::told)
    }

    async fn may_open_files(&self, caller: &Caller, chat: &ConversationId) -> Result<(), Shut> {
        self.0
            .may_open_files(caller, chat)
            .await
            .map_err(Shut::told)
    }

    async fn read(
        &self,
        caller: &Caller,
        chat: &ConversationId,
    ) -> Result<ConversationView, Unread> {
        let read = self.0.read(caller, chat).await;
        read.map_err(unread(names::CONVERSATION_READ))
    }

    async fn earlier(
        &self,
        caller: &Caller,
        chat: &ConversationId,
        Between { before, after }: Between,
    ) -> Result<ConversationEarlier, Unread> {
        self.0
            .earlier(caller, chat, &before, after.as_ref())
            .await
            .map_err(unread(names::CONVERSATION_READ_EARLIER))
    }

    async fn list(
        &self,
        caller: &Caller,
        archived: bool,
    ) -> Result<ConversationListResult, Unread> {
        let listed = self.0.list(caller, archived).await;
        listed.map_err(unread(names::CONVERSATION_LIST))
    }

    async fn observe(
        &self,
        caller: &Caller,
        archived: bool,
        from: Option<ConversationObserveCursor>,
    ) -> Result<ConversationObserveResult, Unread> {
        let page = self.0.observe(caller, archived, from).await;
        page.map_err(unread(names::CONVERSATION_OBSERVE))
    }
}

fn not_placed(refused: WebhookRefused) -> NotPlaced {
    NotPlaced {
        why: Shut::told(refused.code),
        applied: refused.applied,
    }
}

#[async_trait]
impl WebhookPlaces for Door {
    async fn place(
        &self,
        caller: &Caller,
        Followed { webhook, chat }: Followed,
        with_newest: bool,
    ) -> Result<ConversationWebhookCursorResult, NotPlaced> {
        self.0
            .webhook_place(caller, webhook, chat, with_newest)
            .await
            .map_err(not_placed)
    }

    async fn start_over(
        &self,
        caller: &Caller,
        Followed { webhook, chat }: Followed,
        request: Uuid,
    ) -> Result<ConversationWebhookResetResult, NotPlaced> {
        self.0
            .restart_webhook(caller, webhook, chat, request)
            .await
            .map_err(not_placed)
    }
}

impl ReplyTimes for Door {
    fn asked_now(&self, chat: &ConversationId, turn: &str) -> Arc<dyn AdmissionNotice> {
        self.0.asked_now(chat, turn)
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
        upload_door: door.clone(),
        phone: door.clone(),
        views: door.clone(),
        times: door.clone(),
        places: door,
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
    let state = &crate::product::issue_access::tests::with_work_areas(state.clone());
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

struct Standing(AdmittedAs);

#[async_trait]
impl Gate for Standing {
    async fn admit(
        &self,
        connected: &AuthenticatedSession,
        _: &'static str,
        _: &str,
        _: &serde_json::Value,
    ) -> Result<Allowed, NotAdmitted> {
        Ok(Allowed {
            session: connected.clone(),
            admitted_as: self.0.clone(),
        })
    }
}

pub(in crate::product) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
    initiation: Initiation,
) -> OutgoingMessage {
    let state = with_sessions_area(state);
    let gate = Standing(admitted_as(&initiation).expect("a person's request"));
    let nowhere = Journaled::Nowhere;
    let asks = standing_of(&state);
    answer_in_a_lane(&state, session.clone(), frame, &gate, None, asks, nowhere).await
}

pub(crate) fn with_calls(state: &ProductRouteState, calls: Arc<VoiceCalls>) -> ProductRouteState {
    state.clone().with_areas(area(state, Some(calls)).routes())
}

pub(crate) async fn delete_chat(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    chat: &str,
    request_id: &str,
) -> Result<ConversationMutationResult, Refused<ConversationErrorCode>> {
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
