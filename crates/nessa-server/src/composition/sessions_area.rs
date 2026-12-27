use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_sessions::methods::names;
use nessa_contract_sessions::shapes::{
    SessionObserveCursor, SessionView, SessionsGetWebhookCursorResult, SessionsListAllResult,
    SessionsListResult, SessionsResetWebhookCursorResult,
};
use nessa_conversation::application::{AccessAction, PermissionRuleCatalog};
use nessa_gateway::product::{
    admission_code, admit_grant, admit_now, ChatAccess, NotRead, ProductRouteState,
};
use nessa_gateway_frame::{Caller, Routes};
use nessa_gateway_sessions::{
    voice::application::VoiceCalls, Between, CallDoor, ChatDoor, ChatViews, Followed, NotPlaced,
    Opened, PhoneDoor, ReplyTimes, SessionsArea, Shut, Unread, UploadDoor, WebhookPlaces,
};
use nessa_sdk::executions::AdmissionNotice;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationId};
use nessa_session_view::view::ConversationEarlier;
use nessa_webhook_delivery::webhooks::infrastructure::WebhookRuntime;
use nessa_webhook_delivery::webhooks::places::{
    complete_place, complete_restart, retained, PlaceContext, WebhookRefused,
};
use uuid::Uuid;

pub(super) fn sessions(
    product: &ProductRouteState,
    calls: Option<Arc<VoiceCalls>>,
    webhooks: Option<Arc<WebhookRuntime>>,
) -> Routes {
    let conversation = &product.conversation;
    let door = Arc::new(Door(ChatAccess::over(product.clone()), webhooks));
    SessionsArea {
        door: door.clone(),
        call_door: door.clone(),
        upload_door: door.clone(),
        phone: door.clone(),
        views: door.clone(),
        times: door.clone(),
        places: door,
        calls,
        service: conversation.service.as_deref().cloned(),
        rules: conversation
            .permission_rules
            .clone()
            .map(|rules| rules as Arc<dyn PermissionRuleCatalog>),
        issues: product
            .issues
            .as_ref()
            .and_then(|issues| issues.sources().cloned()),
        teams: product.accounts.group_admission.clone(),
        attachments: product.files.attachments.clone(),
        access: product.access.clone(),
        clock: product.clock.clone(),
    }
    .routes()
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

#[async_trait]
impl UploadDoor for Door {
    async fn may_upload(&self, caller: &Caller, chat: &ConversationId) -> Result<(), Shut> {
        self.0.may_upload(caller, chat).await.map_err(Shut::told)
    }
}
