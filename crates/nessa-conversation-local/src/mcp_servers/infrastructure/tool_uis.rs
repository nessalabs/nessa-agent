use nessa_conversation::application::conversation_session;
use nessa_agent_domain::{agent_execution::tools::McpTool, mcp_apps::UiResourceUri};
use nessa_agent_ports::agent_execution::mcp_servers::McpDeclaredUis;
use nessa_projection::McpToolUis;
use nessa_session_view::domain::ConversationId;
use std::sync::Arc;

/// The conversation view's tool UI lookup, answered from the tools the
/// conversation's own session of the server last listed, over the gateway's
/// connection.
pub struct ListedToolUis(pub Arc<dyn McpDeclaredUis>);
impl McpToolUis for ListedToolUis {
    fn resource_uri(&self, conversation: &ConversationId, call: &McpTool) -> Option<UiResourceUri> {
        self.0
            .tool_ui(&conversation_session(conversation), call)
            .and_then(|ui| ui.resource_uri().cloned())
    }
}
