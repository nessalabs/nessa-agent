mod refusals;
mod service;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_agent_domain::agent_execution::tools::MAX_MCP_NAME_BYTES;
use nessa_agent_domain::mcp_apps::{APP_MIME_TYPE, MAX_UI_URI_BYTES};
use nessa_contract_work::methods::{
    McpAppsCallTool, McpAppsCallToolError, McpAppsGetResource, McpAppsGetResourceError,
    McpAppsRelease, McpAppsReleaseError, McpAppsSendMessage, McpAppsSendMessageError,
    McpAppsSetModelContext, McpAppsSetModelContextError,
};
use nessa_contract_work::{
    limits::{MAX_MCP_CONTEXT_BYTES, MIN_MCP_MESSAGE_CHARACTERS},
    shapes::{
        McpAppReference, McpAppsCallToolParams, McpAppsCallToolResult, McpAppsGetResourceParams,
        McpAppsGetResourceResult, McpAppsReleaseParams, McpAppsSendMessageParams,
        McpAppsSendMessageResult, McpAppsSetModelContextParams,
    },
};
use nessa_conversation::application::{
    ConversationCaller, McpAppCall, McpAppContextUpdate, McpAppMessage, McpAppRead, McpAppRef,
    McpAppResource, RESOURCE_TICKET_LIFETIME_MS,
};
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
use nessa_product_codecs::mcp_apps::names_an_app;
use nessa_product_values::limits::MAX_MCP_MESSAGE_BYTES;
use nessa_product_values::shapes::SessionMutationResult;
use nessa_product_values::SharedRefusal;
use nessa_session_view::domain::ConversationId;

use crate::chat_refusals::{refused, ChatFailed};
use crate::page_limits::{ui_csp, ui_permissions};

pub use service::ServiceAppCalls;

#[async_trait]
pub trait AppCalls: Send + Sync {
    async fn call_tool(
        &self,
        chat: ConversationId,
        by: ConversationCaller,
        call: McpAppCall,
    ) -> Result<String, ChatFailed>;

    async fn read_resource(
        &self,
        chat: ConversationId,
        by: ConversationCaller,
        read: McpAppRead,
    ) -> Result<McpAppResource, ChatFailed>;

    async fn send_message(
        &self,
        chat: ConversationId,
        by: ConversationCaller,
        message: McpAppMessage,
    ) -> Result<String, ChatFailed>;

    async fn set_context(
        &self,
        chat: ConversationId,
        by: ConversationCaller,
        update: McpAppContextUpdate,
    ) -> Result<(), ChatFailed>;

    async fn release(
        &self,
        chat: ConversationId,
        by: ConversationCaller,
        app: McpAppRef,
    ) -> Result<(), ChatFailed>;
}

pub struct McpAppsArea {
    pub calls: Option<Arc<dyn AppCalls>>,
}

impl McpAppsArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<McpAppsCallTool, _>(&area)
            .on::<McpAppsGetResource, _>(&area)
            .on::<McpAppsSendMessage, _>(&area)
            .on::<McpAppsSetModelContext, _>(&area)
            .on::<McpAppsRelease, _>(&area)
    }

    fn calls<E>(&self) -> Result<&dyn AppCalls, Refused<E>> {
        self.calls
            .as_deref()
            .ok_or(Refused::Shared(SharedRefusal::NotSupported))
    }
}

struct Asked {
    chat: ConversationId,
    app: McpAppRef,
    by: ConversationCaller,
}

fn asked<E>(
    caller: &Caller,
    chat: &str,
    app: McpAppReference,
    request_id: String,
) -> Result<Asked, Refused<E>> {
    within(names_an_app(&app))?;
    Ok(Asked {
        chat: ConversationId::new(chat).map_err(|_| malformed())?,
        app: McpAppRef {
            execution_id: app.turn_id,
            tool_id: app.tool_id,
            instance_id: app.instance_id,
        },
        by: ConversationCaller::signed_in(caller.session(), request_id),
    })
}

fn malformed<E>() -> Refused<E> {
    Refused::Shared(SharedRefusal::InvalidRequest)
}

fn within<E>(kept: bool) -> Result<(), Refused<E>> {
    kept.then_some(()).ok_or_else(malformed)
}

fn is_name(value: &str) -> bool {
    !value.is_empty() && value.len() <= MAX_MCP_NAME_BYTES
}

fn done(request_id: String) -> SessionMutationResult {
    SessionMutationResult {
        request_id,
        applied: true,
    }
}

#[async_trait]
impl Handle<McpAppsCallTool> for McpAppsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: McpAppsCallToolParams,
    ) -> Result<McpAppsCallToolResult, Refused<McpAppsCallToolError>> {
        let calls = self.calls()?;
        within(is_name(&params.server) && is_name(&params.tool))?;
        let Asked { chat, app, by } = asked(
            caller,
            &params.session_id,
            params.mount_id,
            params.request_id,
        )?;
        let call = McpAppCall {
            app,
            server: params.server,
            tool: params.tool,
            arguments_json: params.arguments_json,
        };
        let result_json = calls.call_tool(chat, by, call).await.map_err(refused)?;
        Ok(McpAppsCallToolResult { result_json })
    }
}

#[async_trait]
impl Handle<McpAppsGetResource> for McpAppsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: McpAppsGetResourceParams,
    ) -> Result<McpAppsGetResourceResult, Refused<McpAppsGetResourceError>> {
        let calls = self.calls()?;
        within(is_name(&params.server) && params.uri.len() <= MAX_UI_URI_BYTES)?;
        let Asked { chat, app, by } = asked(
            caller,
            &params.session_id,
            params.mount_id,
            params.request_id,
        )?;
        let read = McpAppRead {
            app,
            server: params.server,
            uri: params.uri,
        };
        let resource = calls.read_resource(chat, by, read).await.map_err(refused)?;
        Ok(McpAppsGetResourceResult {
            uri: resource.uri,
            media_type: APP_MIME_TYPE.into(),
            size: resource.size as u64,
            sha256: resource.sha256,
            ticket: resource.ticket,
            expires_in_ms: RESOURCE_TICKET_LIFETIME_MS,
            csp: ui_csp(&resource.csp),
            permissions: ui_permissions(resource.permissions),
            domain: resource.domain,
            prefers_border: resource.prefers_border,
        })
    }
}

#[async_trait]
impl Handle<McpAppsSendMessage> for McpAppsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: McpAppsSendMessageParams,
    ) -> Result<McpAppsSendMessageResult, Refused<McpAppsSendMessageError>> {
        let calls = self.calls()?;
        let characters = params.text.chars().take(MIN_MCP_MESSAGE_CHARACTERS).count();
        within(
            is_name(&params.server)
                && characters == MIN_MCP_MESSAGE_CHARACTERS
                && params.text.len() <= MAX_MCP_MESSAGE_BYTES,
        )?;
        let Asked { chat, app, by } = asked(
            caller,
            &params.session_id,
            params.mount_id,
            params.request_id,
        )?;
        let message = McpAppMessage {
            app,
            server: params.server,
            text: params.text,
        };
        let execution_id = calls
            .send_message(chat, by, message)
            .await
            .map_err(refused)?;
        Ok(McpAppsSendMessageResult { turn_id })
    }
}

#[async_trait]
impl Handle<McpAppsSetModelContext> for McpAppsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: McpAppsSetModelContextParams,
    ) -> Result<SessionMutationResult, Refused<McpAppsSetModelContextError>> {
        let calls = self.calls()?;
        let fits = |part: &Option<String>| {
            part.as_ref()
                .is_none_or(|part| part.len() <= MAX_MCP_CONTEXT_BYTES)
        };
        within(
            is_name(&params.server) && fits(&params.text) && fits(&params.structured_content_json),
        )?;
        let Asked { chat, app, by } = asked(
            caller,
            &params.session_id,
            params.mount_id,
            params.request_id.clone(),
        )?;
        let update = McpAppContextUpdate {
            app,
            server: params.server,
            text: params.text,
            structured_content_json: params.structured_content_json,
        };
        calls.set_context(chat, by, update).await.map_err(refused)?;
        Ok(done(params.request_id))
    }
}

#[async_trait]
impl Handle<McpAppsRelease> for McpAppsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: McpAppsReleaseParams,
    ) -> Result<SessionMutationResult, Refused<McpAppsReleaseError>> {
        let calls = self.calls()?;
        let Asked { chat, app, by } = asked(
            caller,
            &params.session_id,
            params.mount_id,
            params.request_id.clone(),
        )?;
        calls.release(chat, by, app).await.map_err(refused)?;
        Ok(done(params.request_id))
    }
}
