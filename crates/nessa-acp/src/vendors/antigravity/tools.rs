//! How `agy` names the MCP tools it calls, read back into the server and tool
//! Nessa configured.
//!
//! `agy` 1.5.25 reports an MCP call under one flat `name`,
//! `mcp_<server>_<tool>`, and nothing else says which server it was. Server
//! and tool names may both hold underscores, so the split is decided by the
//! servers this session was opened with, never guessed from the string: a name
//! that matches no opened server is reported as a plain tool.

use crate::fields::identifier;
use crate::json_rpc::protocol;
use crate::tools::wire::tool_call as acp_tool_call;
use nessa_agent_domain::agent_execution::tools::{McpTool, ToolCallUpdate};
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_agent_ports::agent_execution::tools::ToolReviewInput;
use serde_json::Value;
use std::sync::Arc;

/// What every MCP tool name starts with.
const MCP_PREFIX: &str = "mcp_";

/// The server and tool a flat `agy` tool name stands for, among `servers`.
///
/// The longest opened server name that fits wins, so `mcp_a_b_c` with servers
/// `a` and `a_b` is tool `c` on `a_b`.
pub(super) fn mcp_tool(name: &str, servers: &[String]) -> Option<McpTool> {
    let rest = name.strip_prefix(MCP_PREFIX)?;
    servers
        .iter()
        .filter_map(|server| {
            let tool = rest.strip_prefix(server.as_str())?.strip_prefix('_')?;
            (!tool.is_empty()).then_some((server, tool))
        })
        .max_by_key(|(server, _)| server.len())
        .and_then(|(server, tool)| McpTool::new(server.as_str(), tool).ok())
}

fn flat_name(value: &Value) -> Option<&str> {
    value
        .get("name")
        .and_then(Value::as_str)
        .filter(|name| !name.is_empty())
}

/// One `tool_call` or `tool_call_update`, with the MCP tool it names.
pub(super) fn tool_call(
    value: &Value,
    servers: &Arc<[String]>,
) -> Result<ToolCallUpdate, AgentError> {
    let mut update = acp_tool_call(value)?;
    if let Some(flat) = flat_name(value) {
        if let Some(mcp) = mcp_tool(flat, servers) {
            let qualified = format!("{}/{}", mcp.server(), mcp.tool());
            if nessa_agent_domain::agent_execution::tools::is_valid_tool_name(&qualified) {
                update = update.with_tool_name(qualified);
            }
            return Ok(update.with_mcp_tool(mcp));
        }
        if nessa_agent_domain::agent_execution::tools::is_valid_tool_name(flat) {
            return Ok(update.with_tool_name(flat));
        }
    }
    if let Some(kind) = *update.kind() {
        update = update.with_tool_name(crate::tools::wire::kind_spelling(kind));
    }
    Ok(update)
}

/// What a permission request asks the person to review: the server and tool,
/// or `agy`'s own name for a tool that is not an MCP call, and its input.
pub(super) fn permission_input(
    request: &Value,
    servers: &Arc<[String]>,
) -> Result<ToolReviewInput, AgentError> {
    let tool = request
        .get("toolCall")
        .ok_or_else(|| protocol("missing permission tool"))?;
    identifier(tool, "toolCallId")?;
    let name = match flat_name(tool) {
        Some(flat) => match mcp_tool(flat, servers) {
            Some(mcp) => format!("{}/{}", mcp.server(), mcp.tool()),
            None => flat.to_owned(),
        },
        None => tool
            .get("title")
            .and_then(Value::as_str)
            .filter(|title| !title.is_empty())
            .ok_or_else(|| protocol("permission request names no tool"))?
            .to_owned(),
    };
    let arguments = tool
        .get("rawInput")
        .filter(|arguments| arguments.is_object())
        .ok_or_else(|| protocol("permission request carries no reviewable input"))?;
    Ok(ToolReviewInput {
        name,
        arguments_json: arguments.to_string(),
    })
}
