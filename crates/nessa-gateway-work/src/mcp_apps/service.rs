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

use super::AppCalls;
use crate::chat_refusals::ChatFailed;

pub struct ServiceAppCalls(pub Arc<ConversationService>);

fn failed(command: ProductMethod) -> impl Fn(ConversationError) -> ChatFailed {
    move |error| ChatFailed {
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
    ) -> Result<String, ChatFailed> {
        let answer = self.0.call_app_tool(chat, by, call).await;
        answer.map_err(failed(ProductMethod::McpCallTool))
    }

    async fn read_resource(
        &self,
        chat: ConversationId,
        by: ConversationCaller,
        read: McpAppRead,
    ) -> Result<McpAppResource, ChatFailed> {
        let resource = self.0.read_app_resource(chat, by, read).await;
        resource.map_err(failed(ProductMethod::McpReadResource))
    }

    async fn send_message(
        &self,
        chat: ConversationId,
        by: ConversationCaller,
        message: McpAppMessage,
    ) -> Result<String, ChatFailed> {
        let sent = self.0.send_app_message(chat, by, message).await;
        sent.map_err(failed(ProductMethod::McpSendMessage))
    }

    async fn set_context(
        &self,
        chat: ConversationId,
        by: ConversationCaller,
        update: McpAppContextUpdate,
    ) -> Result<(), ChatFailed> {
        let held = self.0.update_app_model_context(chat, by, update).await;
        held.map_err(failed(ProductMethod::McpUpdateModelContext))
    }

    async fn release(
        &self,
        chat: ConversationId,
        by: ConversationCaller,
        app: McpAppRef,
    ) -> Result<(), ChatFailed> {
        let released = self.0.release_app(chat, by, app).await;
        released.map_err(failed(ProductMethod::McpReleaseApp))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_workarea_036_the_service_says_why_and_whether_anything_happened() {
        use nessa_protocol::product_contract::generated::ConversationErrorCode as Code;
        let app = ConversationError::McpApp;
        for (error, code, nothing_happened) in [
            (
                ConversationError::NotFound,
                Code::ConversationNotFound,
                true,
            ),
            (
                app(McpAppError::ApprovalDenied),
                Code::McpApprovalDenied,
                true,
            ),
            (app(McpAppError::TimedOut), Code::McpTimedOut, false),
            (
                ConversationError::Unavailable,
                Code::TemporarilyUnavailable,
                false,
            ),
            (ConversationError::Audit, Code::AuditUnavailable, false),
            (
                ConversationError::AfterItBegan(Box::new(ConversationError::TurnRunning)),
                Code::TurnRunning,
                false,
            ),
        ] {
            for command in [
                ProductMethod::McpCallTool,
                ProductMethod::McpReadResource,
                ProductMethod::McpSendMessage,
                ProductMethod::McpUpdateModelContext,
                ProductMethod::McpReleaseApp,
            ] {
                let expected = ChatFailed {
                    code,
                    remote: None,
                    nothing_happened,
                };
                assert_eq!(failed(command)(error.clone()), expected);
            }
        }
        let remote = |code| {
            let error = app(McpAppError::Remote(Some((code, "gone".into()))));
            failed(ProductMethod::McpCallTool)(error)
        };
        let answered = remote(-32_000);
        assert_eq!(answered.code, Code::McpRemoteError);
        assert_eq!(answered.remote, remote_details(-32_000, "gone"));
        assert!(!answered.nothing_happened);
        assert_eq!(remote(i64::MAX).remote, None);
    }
}
