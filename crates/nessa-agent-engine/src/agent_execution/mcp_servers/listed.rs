//! What a bounded look at a server's tools read.
#![deny(missing_docs)]

use nessa_agent_domain::mcp_apps::ListedTool;

/// What `McpSession::list_tool_pages` read: the tools of the pages it
/// read, and whether the server had more than it read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedPages {
    /// The tools listed on the pages read, in order, at most `MAX_TOOLS`.
    pub tools: Vec<ListedTool>,
    /// Whether the server had more — another page past the bound, or tools
    /// past `MAX_TOOLS` — that was not read.
    pub more: bool,
}
