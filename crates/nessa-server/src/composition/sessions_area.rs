use std::sync::Arc;

use async_trait::async_trait;
use nessa_conversation::application::{AccessAction, PermissionRuleCatalog};
use nessa_gateway::product::{ChatAccess, ProductRouteState};
use nessa_gateway_frame::{Caller, Routes};
use nessa_gateway_sessions::{
    voice::application::VoiceCalls, CallDoor, ChatDoor, Opened, SessionsArea, Shut, UploadDoor,
};
use nessa_session_view::domain::ConversationId;

pub(super) fn sessions(product: &ProductRouteState, calls: Option<Arc<VoiceCalls>>) -> Routes {
    let conversation = &product.conversation;
    let door = Arc::new(Door(ChatAccess::over(product.clone())));
    SessionsArea {
        door: door.clone(),
        call_door: door.clone(),
        upload_door: door,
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
