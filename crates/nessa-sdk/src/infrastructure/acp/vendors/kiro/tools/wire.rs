use crate::application::agent_execution::agents::AgentError;
use crate::application::agent_execution::tools::ToolReviewInput;
use crate::domain::agent_execution::tools::{McpTool, ToolCallUpdate};
use crate::infrastructure::acp::fields::identifier;
use crate::infrastructure::acp::tools::wire::tool_call as acp_tool_call;
use crate::infrastructure::json_rpc::protocol;
use serde_json::Value;
use std::collections::HashMap;

const MAX_TOOLS: usize = 4096;

const MAX_TOOL_NAME_BYTES: usize = 64;

#[derive(Clone, Default)]
pub(in crate::infrastructure::acp::vendors::kiro) struct ObservedTool {
    name: Option<KiroToolName>,
}

#[derive(Clone)]
struct KiroToolName {
    server: Option<String>,
    tool: String,
}

impl KiroToolName {
    fn reviewed(&self) -> String {
        match &self.server {
            Some(server) => format!("{server}/{}", self.tool),
            None => self.tool.clone(),
        }
    }

    fn mcp(&self) -> Option<McpTool> {
        McpTool::new(self.server.as_deref()?, self.tool.as_str()).ok()
    }
}

fn readable(value: Option<&Value>) -> Result<Option<&str>, AgentError> {
    let Some(value) = value else {
        return Ok(None);
    };
    value
        .as_str()
        .filter(|name| {
            !name.is_empty()
                && name.len() <= MAX_TOOL_NAME_BYTES
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
        })
        .map(Some)
        .ok_or_else(|| protocol("Kiro named a tool with an unreadable name"))
}

fn tool_name(value: &Value) -> Result<Option<KiroToolName>, AgentError> {
    let meta = value.pointer("/_meta/kiro");
    let Some(tool) = readable(meta.and_then(|meta| meta.get("toolName")))? else {
        return Ok(None);
    };
    let server = readable(meta.and_then(|meta| meta.get("mcpServerName")))?;
    Ok(Some(KiroToolName {
        server: server.map(str::to_owned),
        tool: tool.to_owned(),
    }))
}

pub(in crate::infrastructure::acp::vendors::kiro) fn tool_call(
    value: &Value,
    tools: &mut HashMap<String, ObservedTool>,
) -> Result<ToolCallUpdate, AgentError> {
    let update = acp_tool_call(value)?;
    let id = identifier(value, "toolCallId")?;
    let name = tool_name(value)?;
    if !tools.contains_key(id) && tools.len() >= MAX_TOOLS {
        return Err(protocol("too many tool calls in one execution"));
    }
    let observed = tools.entry(id.to_owned()).or_default();
    if name.is_some() {
        observed.name = name;
    }
    Ok(match observed.name.as_ref().and_then(KiroToolName::mcp) {
        Some(mcp) => update.with_mcp_tool(mcp),
        None => update,
    })
}

pub(in crate::infrastructure::acp::vendors::kiro) fn permission_input(
    request: &Value,
    tools: &HashMap<String, ObservedTool>,
) -> Result<ToolReviewInput, AgentError> {
    let tool = request
        .get("toolCall")
        .ok_or_else(|| protocol("missing permission tool"))?;
    let id = identifier(tool, "toolCallId")?;
    let arguments = tool
        .get("rawInput")
        .filter(|arguments| arguments.is_object())
        .ok_or_else(|| protocol("permission request carries no reviewable input"))?;
    let name = tool_name(tool)?
        .or_else(|| tools.get(id).and_then(|observed| observed.name.clone()))
        .map(|name| name.reviewed())
        .ok_or_else(|| protocol("permission request names no tool Kiro announced"))?;
    Ok(ToolReviewInput {
        name,
        arguments_json: arguments.to_string(),
    })
}

#[cfg(test)]
#[path = "../../../../../../tests/infrastructure/acp/vendors/kiro/tools/wire.rs"]
mod tests;
