use nessa_agent_domain::agent_execution::tools::McpTool;
use nessa_agent_domain::mcp_apps::UiResourceUri;
use nessa_session_view::domain::ConversationId;

pub trait McpToolUis: Send + Sync {
    fn resource_uri(&self, conversation: &ConversationId, call: &McpTool) -> Option<UiResourceUri>;
}

pub struct NoMcpToolUis;
impl McpToolUis for NoMcpToolUis {
    fn resource_uri(&self, _: &ConversationId, _: &McpTool) -> Option<UiResourceUri> {
        None
    }
}
