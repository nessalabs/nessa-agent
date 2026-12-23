mod refusals;
mod service;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_agent_domain::agent_execution::tools::MAX_MCP_NAME_BYTES;
use nessa_agent_domain::mcp_apps::{APP_MIME_TYPE, MAX_UI_URI_BYTES};
use nessa_conversation::application::{
    ConversationCaller, McpAppCall, McpAppContextUpdate, McpAppMessage, McpAppRead, McpAppRef,
    McpAppResource, RESOURCE_TICKET_LIFETIME_MS,
};
use nessa_conversation::mcp_apps_wire::{named_app, ui_csp, ui_permissions};
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
use nessa_product_values::SharedRefusal;
use nessa_protocol::product::generated::{
    ConversationMutationResult, McpAppReference, McpCallToolParams, McpCallToolResult,
    McpReadResourceParams, McpReadResourceResult, McpReleaseAppParams, McpRemoteErrorDetails,
    McpSendMessageParams, McpSendMessageResult, McpUpdateModelContextParams, MAX_MCP_CONTEXT_BYTES,
    MIN_MCP_MESSAGE_CHARACTERS,
};
use nessa_protocol::product::methods::{
    McpCallTool, McpCallToolError, McpReadResource, McpReadResourceError, McpReleaseApp,
    McpReleaseAppError, McpSendMessage, McpSendMessageError, McpUpdateModelContext,
    McpUpdateModelContextError,
};
use nessa_protocol::product_contract::generated::{ConversationErrorCode, MAX_MCP_MESSAGE_BYTES};
use nessa_session_view::domain::ConversationId;

use self::refusals::refused;

pub use service::ServiceAppCalls;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallFailed {
    pub code: ConversationErrorCode,
    pub remote: Option<McpRemoteErrorDetails>,
    pub nothing_happened: bool,
}

#[async_trait]
pub trait AppCalls: Send + Sync {
    async fn call_tool(
        &self,
        chat: ConversationId,
        by: ConversationCaller,
        call: McpAppCall,
    ) -> Result<String, CallFailed>;

    async fn read_resource(
        &self,
        chat: ConversationId,
        by: ConversationCaller,
        read: McpAppRead,
    ) -> Result<McpAppResource, CallFailed>;

    async fn send_message(
        &self,
        chat: ConversationId,
        by: ConversationCaller,
        message: McpAppMessage,
    ) -> Result<String, CallFailed>;

    async fn set_context(
        &self,
        chat: ConversationId,
        by: ConversationCaller,
        update: McpAppContextUpdate,
    ) -> Result<(), CallFailed>;

    async fn release(
        &self,
        chat: ConversationId,
        by: ConversationCaller,
        app: McpAppRef,
    ) -> Result<(), CallFailed>;
}

pub struct McpAppsArea {
    pub calls: Option<Arc<dyn AppCalls>>,
}

impl McpAppsArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<McpCallTool, _>(&area)
            .on::<McpReadResource, _>(&area)
            .on::<McpSendMessage, _>(&area)
            .on::<McpUpdateModelContext, _>(&area)
            .on::<McpReleaseApp, _>(&area)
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
    Ok(Asked {
        chat: ConversationId::new(chat).map_err(|_| malformed())?,
        app: named_app(app).ok_or_else(malformed)?,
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

fn done(request_id: String) -> ConversationMutationResult {
    ConversationMutationResult {
        request_id,
        applied: true,
    }
}

#[async_trait]
impl Handle<McpCallTool> for McpAppsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: McpCallToolParams,
    ) -> Result<McpCallToolResult, Refused<McpCallToolError>> {
        let calls = self.calls()?;
        within(is_name(&params.server) && is_name(&params.tool))?;
        let Asked { chat, app, by } = asked(
            caller,
            &params.conversation_id,
            params.app,
            params.request_id,
        )?;
        let call = McpAppCall {
            app,
            server: params.server,
            tool: params.tool,
            arguments_json: params.arguments_json,
        };
        let result_json = calls.call_tool(chat, by, call).await.map_err(refused)?;
        Ok(McpCallToolResult { result_json })
    }
}

#[async_trait]
impl Handle<McpReadResource> for McpAppsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: McpReadResourceParams,
    ) -> Result<McpReadResourceResult, Refused<McpReadResourceError>> {
        let calls = self.calls()?;
        within(is_name(&params.server) && params.uri.len() <= MAX_UI_URI_BYTES)?;
        let Asked { chat, app, by } = asked(
            caller,
            &params.conversation_id,
            params.app,
            params.request_id,
        )?;
        let read = McpAppRead {
            app,
            server: params.server,
            uri: params.uri,
        };
        let resource = calls.read_resource(chat, by, read).await.map_err(refused)?;
        Ok(McpReadResourceResult {
            uri: resource.uri,
            mime_type: APP_MIME_TYPE.into(),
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
impl Handle<McpSendMessage> for McpAppsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: McpSendMessageParams,
    ) -> Result<McpSendMessageResult, Refused<McpSendMessageError>> {
        let calls = self.calls()?;
        let characters = params.text.chars().take(MIN_MCP_MESSAGE_CHARACTERS).count();
        within(
            is_name(&params.server)
                && characters == MIN_MCP_MESSAGE_CHARACTERS
                && params.text.len() <= MAX_MCP_MESSAGE_BYTES,
        )?;
        let Asked { chat, app, by } = asked(
            caller,
            &params.conversation_id,
            params.app,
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
        Ok(McpSendMessageResult { execution_id })
    }
}

#[async_trait]
impl Handle<McpUpdateModelContext> for McpAppsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: McpUpdateModelContextParams,
    ) -> Result<ConversationMutationResult, Refused<McpUpdateModelContextError>> {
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
            &params.conversation_id,
            params.app,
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
impl Handle<McpReleaseApp> for McpAppsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: McpReleaseAppParams,
    ) -> Result<ConversationMutationResult, Refused<McpReleaseAppError>> {
        let calls = self.calls()?;
        let Asked { chat, app, by } = asked(
            caller,
            &params.conversation_id,
            params.app,
            params.request_id.clone(),
        )?;
        calls.release(chat, by, app).await.map_err(refused)?;
        Ok(done(params.request_id))
    }
}
