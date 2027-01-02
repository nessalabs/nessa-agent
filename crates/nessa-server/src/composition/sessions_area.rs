use async_trait::async_trait;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_contract_sessions::{methods::names, shapes::*};
use nessa_conversation::application::{
    ConversationCaller, ConversationError, ConversationService, GrantedConversationRead,
    PermissionRuleCatalog, ReadOpening, WatchCatalogue,
};
use nessa_gateway::product::{
    admission_code, admit_grant, admit_now, ChatAccess, NotRead, ProductRouteState,
};
use nessa_gateway_chat_work::{ChatWorkArea, OpensChats, ServiceChatWork};
use nessa_gateway_definitions::DefinitionsArea;
use nessa_gateway_frame::{Caller, Routes};
use nessa_gateway_project_files::{ProjectFilesArea, ServiceProjectFiles};
use nessa_gateway_project_tools::{ProjectToolsArea, ServiceToolChoices};
use nessa_gateway_sessions::{voice::application::VoiceCalls, *};
use nessa_gateway_timers::{ServiceTimers, TimerDoor, TimersArea};
use nessa_peer_gateways::infrastructure::PeerLiveRecordSelection;
use nessa_product_values::SharedRefusal;
use nessa_sdk::executions::AdmissionNotice;
use nessa_session_view::{domain::ConversationId, view::ConversationEarlier};
use nessa_webhook_delivery::webhooks::{
    infrastructure::WebhookRuntime,
    places::{complete_place, complete_restart, retained, PlaceContext, WebhookRefused},
};
use std::sync::Arc;
use tokio::sync::watch;
use uuid::Uuid;

pub(super) fn sessions(
    product: &ProductRouteState,
    calls: Option<Arc<VoiceCalls>>,
    webhooks: Option<Arc<WebhookRuntime>>,
    set_aside: Arc<dyn SetAside>,
    definitions: Option<Arc<DefinitionsArea>>,
    catalogue_watches: Option<Arc<dyn WatchCatalogue>>,
) -> (Routes, SessionFollows) {
    let conversation = &product.conversation;
    let door = Arc::new(Door(ChatAccess::over(product.clone()), webhooks));
    let routes = SessionsArea {
        door: door.clone(),
        call_door: door.clone(),
        views: door.clone(),
        times: door.clone(),
        places: door.clone(),
        calls,
        service: conversation.service.as_deref().cloned(),
        rules: conversation
            .permission_rules
            .clone()
            .map(|r| r as Arc<dyn PermissionRuleCatalog>),
        issues: product.issues.as_ref().and_then(|i| i.sources().cloned()),
        teams: product.accounts.group_admission.clone(),
        saved: definitions.map(|area| Arc::new(StartsSaved(area)) as Arc<dyn SavedStartDoor>),
        attachments: product.files.attachments.clone(),
        access: product.access.clone(),
        clock: product.clock.clone(),
        set_aside,
    }
    .routes();
    let project_files = ProjectFilesArea {
        files: Arc::new(ServiceProjectFiles(
            conversation.service.as_deref().cloned(),
        )),
    };
    let project_tools = ProjectToolsArea {
        tools: Arc::new(ServiceToolChoices(conversation.service.as_deref().cloned())),
    };
    let timers = TimersArea {
        door: door.clone(),
        timers: Arc::new(ServiceTimers(conversation.service.as_deref().cloned())),
    };
    let chat_work = ChatWorkArea {
        door: door.clone(),
        work: Arc::new(ServiceChatWork(conversation.service.as_deref().cloned())),
    };
    let follows = SessionFollows {
        door,
        service: conversation.service.clone(),
        record_watches: product.reads.record_watches.clone(),
        catalogue_watches,
        follow_name: product.follow_name.clone(),
        view_clock: product.view_clock.clone(),
        focus: product.follow_focus.clone(),
        event_readers: product.event_readers.clone(),
    };
    let routes = routes
        .join(project_files.routes())
        .join(project_tools.routes())
        .join(timers.routes())
        .join(chat_work.routes());
    (routes, follows)
}

struct StartsSaved(Arc<DefinitionsArea>);

#[async_trait]
impl SavedStartDoor for StartsSaved {
    async fn may_start(&self, caller: &Caller, call: &'static str) -> Result<(), SharedRefusal> {
        self.0.may_use(caller, call).await
    }
}

struct Door(ChatAccess, Option<Arc<WebhookRuntime>>);

#[async_trait]
impl ChatDoor for Door {
    async fn open(
        &self,
        method: &'static str,
        caller: &Caller,
        chat: ConversationId,
        request_id: String,
    ) -> Result<Opened, Shut> {
        match self.0.open(method, caller, &chat, request_id).await {
            Ok(acting) => Ok(Opened { chat, acting }),
            Err(code) => Err(Shut::told(code)),
        }
    }

    async fn may_read(&self, caller: &Caller, chat: &ConversationId) -> Result<(), Shut> {
        self.0.reads(caller, chat).await.map_err(Shut::told)
    }
}

#[async_trait]
impl TimerDoor for Door {
    async fn open(
        &self,
        method: &'static str,
        caller: &Caller,
        chat: &ConversationId,
        request_id: String,
    ) -> Result<ConversationCaller, &'static str> {
        self.0.open(method, caller, chat, request_id).await
    }
}

#[async_trait]
impl OpensChats for Door {
    async fn open(
        &self,
        method: &'static str,
        caller: &Caller,
        chat: &ConversationId,
        request_id: String,
    ) -> Result<ConversationCaller, &'static str> {
        self.0.open(method, caller, chat, request_id).await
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

fn not_placed(refused: WebhookRefused) -> NotPlaced {
    NotPlaced {
        why: Shut::told(refused.code),
        applied: refused.applied,
    }
}

fn place_context(state: &ProductRouteState) -> PlaceContext<'_> {
    PlaceContext {
        clock: state.clock.as_ref(),
        policy: state.policy.as_ref(),
        gateway: &state.gateway,
        passive_read: state
            .reads
            .passive_read
            .as_ref()
            .map(|(r, c, g)| (r.as_ref(), c.as_ref(), g.as_ref())),
        conversation_access: state.reads.conversation_access.as_deref(),
        admission_code,
    }
}

#[async_trait]
impl WebhookPlaces for Door {
    async fn place(
        &self,
        caller: &Caller,
        Followed { webhook, chat }: Followed,
        with_newest: bool,
    ) -> Result<SessionsGetWebhookCursorResult, NotPlaced> {
        let (state, session) = (self.0.state().clone(), caller.session().clone());
        retained(self.1.as_ref(), move |runtime| async move {
            let hold = runtime
                .credentials()
                .hold(session.context().credential_id())
                .await
                .map_err(admission_code)?;
            let session = admit_now(&state, &session, names::SESSIONS_GET_WEBHOOK_CURSOR).await?;
            if with_newest {
                admit_grant(&state, &session, "sessions.history").await?;
            }
            let ctx = place_context(&state);
            complete_place(&ctx, &runtime, session, hold, webhook, chat, with_newest).await
        })
        .await
        .map_err(not_placed)
    }

    async fn start_over(
        &self,
        caller: &Caller,
        Followed { webhook, chat }: Followed,
        request: Uuid,
    ) -> Result<SessionsResetWebhookCursorResult, NotPlaced> {
        let (state, session) = (self.0.state().clone(), caller.session().clone());
        retained(self.1.as_ref(), move |runtime| async move {
            let hold = runtime
                .credentials()
                .hold(session.context().credential_id())
                .await
                .map_err(admission_code)?;
            let session = admit_now(&state, &session, names::SESSIONS_RESET_WEBHOOK_CURSOR).await?;
            admit_grant(&state, &session, "sessions.history").await?;
            let ctx = place_context(&state);
            complete_restart(&ctx, &runtime, session, hold, webhook, chat, request).await
        })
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

#[rustfmt::skip]
#[async_trait]
impl FollowDoor for Door {
    async fn admit_conversation(&self, s: &AuthenticatedSession, c: &ConversationId) -> Result<Option<GrantedConversationRead>, &'static str> { self.0.admit_follow_conversation(s, c).await }
    async fn may_be_copied(&self, s: &AuthenticatedSession, c: &ConversationId) -> Result<bool, ConversationError> { self.0.may_be_copied(s, c).await }
    async fn read_view(&self, svc: &ConversationService, s: &AuthenticatedSession, c: &ConversationId, req: &str, open: ReadOpening, g: Option<&GrantedConversationRead>) -> Result<FollowedView, ConversationError> { let (v, cur, r, cp) = self.0.read_follow_view(svc, s, c, req, open, g).await?; Ok((v, cur, r.map(LiveRoute::new), cp)) }
    fn shared_chat_changes(&self) -> Option<watch::Receiver<u64>> { self.0.shared_chat_changes() }
    fn live_record_changes(&self) -> Option<watch::Receiver<u64>> { self.0.live_record_changes() }
    fn hold_live_record(&self, route: LiveRoute) -> Option<Box<dyn Send + 'static>> { self.0.hold_live_record(route.downcast_ref::<PeerLiveRecordSelection>()?.clone()) }
    async fn admit_list(&self, s: &AuthenticatedSession) -> Result<FollowListScope, &'static str> { self.0.admit_follow_list(s).await }
    async fn admit_rules(&self, s: &AuthenticatedSession) -> Result<(), &'static str> { self.0.admit_follow_rules(s).await }
    fn access_policy_built_from(&self) -> String { self.0.access_policy_built_from() }
    async fn paired_grant_reach(&self, r: &str) -> Result<Option<Vec<PairedGrantEntry>>, ConversationError> { self.0.paired_grant_reach(r).await }
    async fn sees_shared_catalogue(&self, s: &AuthenticatedSession) -> Result<bool, ConversationError> { self.0.sees_shared_catalogue(s).await }
    async fn list_shared(&self, a: bool) -> Result<SharedCatalogueRows, ConversationError> { self.0.list_shared(a).await }
}
