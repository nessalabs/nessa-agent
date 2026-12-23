use std::sync::Arc;

use async_trait::async_trait;
use nessa_conversation::application::{AccessAction, PermissionRuleCatalog};
use nessa_gateway::product::{ChatAccess, ProductRouteState};
use nessa_gateway_frame::{Caller, Routes};
use nessa_gateway_sessions::{ChatDoor, Opened, SessionsArea, Shut};
use nessa_session_view::domain::ConversationId;

pub(super) fn sessions(product: &ProductRouteState) -> Routes {
    let conversation = &product.conversation;
    SessionsArea {
        door: Arc::new(Door(ChatAccess::over(product.clone()))),
        service: conversation.service.as_deref().cloned(),
        rules: conversation
            .permission_rules
            .clone()
            .map(|rules| rules as Arc<dyn PermissionRuleCatalog>),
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
