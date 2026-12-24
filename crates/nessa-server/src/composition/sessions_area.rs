use std::sync::Arc;

use async_trait::async_trait;
use nessa_agent_ports::agent_execution::executions::AdmissionNotice;
use nessa_contract_sessions::methods::names;
use nessa_contract_sessions::shapes::{
    ConversationListResult, ConversationObserveCursor, ConversationObserveResult, ConversationView,
    ConversationWebhookCursorResult, ConversationWebhookResetResult,
};
use nessa_conversation::application::{AccessAction, PermissionRuleCatalog};
use nessa_gateway::product::{ChatAccess, NotRead, ProductRouteState, WebhookRefused};
use nessa_gateway_frame::{Caller, Routes};
use nessa_gateway_sessions::{
    voice::application::VoiceCalls, Between, CallDoor, ChatDoor, ChatViews, Followed, NotPlaced,
    Opened, PhoneDoor, ReplyTimes, SessionsArea, Shut, Unread, UploadDoor, WebhookPlaces,
};
use nessa_session_view::domain::{ConversationApprovalMode, ConversationId};
use nessa_session_view::view::ConversationEarlier;
use uuid::Uuid;

pub(super) fn sessions(product: &ProductRouteState, calls: Option<Arc<VoiceCalls>>) -> Routes {
    let conversation = &product.conversation;
    let door = Arc::new(Door(ChatAccess::over(product.clone())));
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
