use std::sync::Arc;

use async_trait::async_trait;
use nessa_agent_domain::agent_execution::executions::Initiation;
use nessa_agent_ports::agent_execution::executions::AdmissionNotice;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_contract_sessions::methods::names;
use nessa_contract_sessions::methods::{
    SessionsClose, SessionsCloseError, SessionsDelete, SessionsSetModel,
};
use nessa_contract_sessions::shapes::{
    SessionObserveCursor, SessionView, SessionsGetWebhookCursorResult, SessionsListAllResult,
    SessionsListResult, SessionsResetWebhookCursorResult,
};
use nessa_contract_sessions::shapes::{
    SessionsCloseParams, SessionsDeleteParams, SessionsSetModelParams, SessionsSetModelResult,
};
use nessa_gateway_frame::testing::owner;
use nessa_gateway_frame::{Allowed, Gate, Handle, NotAdmitted, Refused};
use nessa_gateway_sessions::{
    voice::application::VoiceCalls, Between, CallDoor, ChatDoor, ChatViews, FollowDoor,
    FollowListScope, Followed, FollowedView, LiveRoute, NotPlaced, Opened, PairedGrantEntry,
    PhoneDoor, ReplyTimes, SessionFollows, SessionsArea, SharedCatalogueRows, Shut, Unread,
    UploadDoor, WebhookPlaces,
};
use nessa_gateway_work::mcp_apps::{AppCalls, McpAppsArea, ServiceAppCalls};
use nessa_peer_gateways::infrastructure::PeerLiveRecordSelection;
use nessa_product_values::shapes::SessionErrorCode;
use nessa_product_values::shapes::SessionMutationResult;
use nessa_product_values::Method;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_session_view::domain::ConversationApprovalMode;
use nessa_session_view::view::ConversationEarlier;

use super::*;
use crate::conversation::application::{
    ConversationService, GrantedConversationRead, PermissionRuleCatalog, ReadOpening,
};
use crate::product::areas::{admitted_as, answer_in_a_lane, standing_of, Journaled};
use crate::product::NotRead;
use tokio::sync::watch;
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

    async fn read(&self, caller: &Caller, chat: &ConversationId) -> Result<SessionView, Unread> {
        let read = self.0.read(caller, chat).await;
        read.map_err(unread(names::SESSIONS_GET))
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
            .map_err(unread(names::SESSIONS_GET_EARLIER))
    }

    async fn list(&self, caller: &Caller, archived: bool) -> Result<SessionsListResult, Unread> {
        let listed = self.0.list(caller, archived).await;
        listed.map_err(unread(names::SESSIONS_LIST))
    }

    async fn observe(
        &self,
        caller: &Caller,
        archived: bool,
        from: Option<SessionObserveCursor>,
    ) -> Result<SessionsListAllResult, Unread> {
        let page = self.0.observe(caller, archived, from).await;
        page.map_err(unread(names::SESSIONS_LIST_ALL))
    }
}

fn not_supported_place() -> NotPlaced {
    NotPlaced {
        why: Shut::told(SessionErrorCode::NotSupported.as_str()),
        applied: nessa_product_values::Applied::No,
    }
}

#[async_trait]
impl WebhookPlaces for Door {
    async fn place(
        &self,
        _caller: &Caller,
        _followed: Followed,
        _with_newest: bool,
    ) -> Result<SessionsGetWebhookCursorResult, NotPlaced> {
        Err(not_supported_place())
    }

    async fn start_over(
        &self,
        _caller: &Caller,
        _followed: Followed,
        _request: Uuid,
    ) -> Result<SessionsResetWebhookCursorResult, NotPlaced> {
        Err(not_supported_place())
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

#[async_trait]
impl FollowDoor for Door {
    async fn admit_conversation(
        &self,
        s: &AuthenticatedSession,
        c: &ConversationId,
    ) -> Result<Option<GrantedConversationRead>, &'static str> {
        self.0.admit_follow_conversation(s, c).await
    }
    async fn may_be_copied(
        &self,
        s: &AuthenticatedSession,
        c: &ConversationId,
    ) -> Result<bool, ConversationError> {
        self.0.may_be_copied(s, c).await
    }
    async fn read_view(
        &self,
        svc: &ConversationService,
        s: &AuthenticatedSession,
        c: &ConversationId,
        req: &str,
        open: ReadOpening,
        g: Option<&GrantedConversationRead>,
    ) -> Result<FollowedView, ConversationError> {
        let (v, cur, route, cp) = self.0.read_follow_view(svc, s, c, req, open, g).await?;
        Ok((v, cur, route.map(LiveRoute::new), cp))
    }
    fn shared_chat_changes(&self) -> Option<watch::Receiver<u64>> {
        self.0.shared_chat_changes()
    }
    fn live_record_changes(&self) -> Option<watch::Receiver<u64>> {
        self.0.live_record_changes()
    }
    fn hold_live_record(&self, route: LiveRoute) -> Option<Box<dyn Send + 'static>> {
        let sel = route.downcast_ref::<PeerLiveRecordSelection>()?.clone();
        self.0.hold_live_record(sel)
    }
    async fn admit_list(&self, s: &AuthenticatedSession) -> Result<FollowListScope, &'static str> {
        self.0.admit_follow_list(s).await
    }
    async fn admit_index_rows(
        &self,
        s: &AuthenticatedSession,
        ids: &[String],
    ) -> Result<(), ConversationError> {
        self.0.admit_follow_index_rows(s, ids).await
    }
    fn access_policy_built_from(&self) -> String {
        self.0.access_policy_built_from()
    }
    async fn paired_grant_reach(
        &self,
        r: &str,
    ) -> Result<Option<Vec<PairedGrantEntry>>, ConversationError> {
        self.0.paired_grant_reach(r).await
    }
    async fn sees_shared_catalogue(
        &self,
        s: &AuthenticatedSession,
    ) -> Result<bool, ConversationError> {
        self.0.sees_shared_catalogue(s).await
    }
    async fn list_shared(&self, a: bool) -> Result<SharedCatalogueRows, ConversationError> {
        self.0.list_shared(a).await
    }
}

pub(crate) fn session_follows(state: &ProductRouteState) -> SessionFollows {
    let door = Arc::new(Door(ChatAccess::over(state.clone())));
    SessionFollows {
        door,
        service: state.conversation.service.clone(),
        record_watches: state.reads.record_watches.clone(),
        catalogue_watches: state.reads.catalogue_watches.clone(),
        follow_name: state.follow_name.clone(),
        view_clock: state.view_clock.clone(),
        focus: state.follow_focus.clone(),
        event_readers: state.event_readers.clone(),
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
    let state = crate::product::issue_access::tests::with_work_areas(state.clone());
    let state = if state.methods_not_set_up().contains(&"sessions.rename") {
        let app_calls = McpAppsArea {
            calls: state
                .conversation
                .service
                .clone()
                .map(|service| Arc::new(ServiceAppCalls(service)) as Arc<dyn AppCalls>),
        };
        let routes = area(&state, None).routes().join(app_calls.routes());
        state.with_areas(routes)
    } else {
        state
    };
    let state =
        if state.follow_openers.answers("issues.follow") {
            state
        } else {
            let openers = state.follow_openers.clone().and(
                crate::product::library_door::tests::work_follows(&state, None),
            );
            state.with_follow_openers(openers)
        };
    if state.follow_openers.answers("sessions.followView") {
        return state;
    }
    let openers = state
        .follow_openers
        .clone()
        .and(Arc::new(session_follows(&state)));
    state.with_follow_openers(openers)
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
) -> Result<SessionMutationResult, Refused<SessionErrorCode>> {
    let params = SessionsDeleteParams {
        session_id: chat.to_owned(),
        request_id: request_id.to_owned(),
        delete_artifacts: None,
    };
    Handle::<SessionsDelete>::handle(&area(state, None).upkeep(), &owner(session.clone()), params)
        .await
}

pub(crate) async fn close_chat(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    chat: &str,
    request_id: &str,
) -> Result<SessionMutationResult, Refused<SessionsCloseError>> {
    let params = SessionsCloseParams {
        session_id: chat.to_owned(),
        request_id: request_id.to_owned(),
    };
    Handle::<SessionsClose>::handle(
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
) -> Result<SessionsSetModelResult, Refused<<SessionsSetModel as Method>::Error>> {
    let params = SessionsSetModelParams {
        session_id: chat.to_owned(),
        request_id: request_id.to_owned(),
        model: "second-model".to_owned(),
        agent: None,
    };
    Handle::<SessionsSetModel>::handle(
        &area(state, None).running(),
        &owner(session.clone()),
        params,
    )
    .await
}
