use std::sync::Arc;

use async_trait::async_trait;
use nessa_conversation::application::{
    error_code, ConversationCaller, ConversationError, ConversationService, McpAppCall,
    McpAppContextUpdate, McpAppError, McpAppMessage, McpAppRead, McpAppRef, McpAppResource,
};
use nessa_conversation::mcp_apps_wire::remote_details;
use nessa_conversation::refused_command::applied;
use nessa_product_values::Applied;
use nessa_protocol::product::generated::ProductMethod;
use nessa_session_view::domain::ConversationId;

use super::{AppCalls, CallFailed};

pub struct ServiceAppCalls(pub Arc<ConversationService>);

fn failed(command: ProductMethod) -> impl Fn(ConversationError) -> CallFailed {
    move |error| CallFailed {
        code: error_code(&error),
        remote: match error.cause() {
            ConversationError::McpApp(McpAppError::Remote(Some((code, message)))) => {
                remote_details(*code, message)
            }
            _ => None,
        },
        nothing_happened: applied(command, &error) == Applied::No,
    }
}

#[async_trait]
impl AppCalls for ServiceAppCalls {
    async fn call_tool(
        &self,
        chat: ConversationId,
        by: ConversationCaller,
        call: McpAppCall,
    ) -> Result<String, CallFailed> {
        let answer = self.0.call_app_tool(chat, by, call).await;
        answer.map_err(failed(ProductMethod::McpCallTool))
    }

    async fn read_resource(
        &self,
        chat: ConversationId,
        by: ConversationCaller,
        read: McpAppRead,
    ) -> Result<McpAppResource, CallFailed> {
        let resource = self.0.read_app_resource(chat, by, read).await;
        resource.map_err(failed(ProductMethod::McpReadResource))
    }

    async fn send_message(
        &self,
        chat: ConversationId,
        by: ConversationCaller,
        message: McpAppMessage,
    ) -> Result<String, CallFailed> {
        let sent = self.0.send_app_message(chat, by, message).await;
        sent.map_err(failed(ProductMethod::McpSendMessage))
    }

    async fn set_context(
        &self,
        chat: ConversationId,
        by: ConversationCaller,
        update: McpAppContextUpdate,
    ) -> Result<(), CallFailed> {
        let held = self.0.update_app_model_context(chat, by, update).await;
        held.map_err(failed(ProductMethod::McpUpdateModelContext))
    }

    async fn release(
        &self,
        chat: ConversationId,
        by: ConversationCaller,
        app: McpAppRef,
    ) -> Result<(), CallFailed> {
        let released = self.0.release_app(chat, by, app).await;
        released.map_err(failed(ProductMethod::McpReleaseApp))
    }
}
