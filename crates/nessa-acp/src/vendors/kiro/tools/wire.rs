use crate::fields::identifier;
use crate::json_rpc::protocol;
use crate::tools::wire::tool_call as acp_tool_call;
use nessa_agent_domain::agent_execution::tools::{McpTool, ToolCallUpdate};
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_agent_ports::agent_execution::tools::ToolReviewInput;
use serde_json::Value;
use std::collections::HashMap;

const MAX_TOOLS: usize = 4096;

const MAX_TOOL_NAME_BYTES: usize = 64;

#[derive(Clone, Default)]
pub(in crate::vendors::kiro) struct ObservedTool {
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

impl ObservedTool {
    pub(in crate::vendors::kiro) fn traced_name(&self) -> Option<String> {
        self.name.as_ref().map(KiroToolName::reviewed)
    }
}

pub(in crate::vendors::kiro) fn tool_call(
    value: &Value,
    tools: &mut HashMap<String, ObservedTool>,
) -> Result<ToolCallUpdate, AgentError> {
    let mut update = acp_tool_call(value)?;
    let id = identifier(value, "toolCallId")?;
    let name = tool_name(value)?;
    if !tools.contains_key(id) && tools.len() >= MAX_TOOLS {
        return Err(protocol("too many tool calls in one execution"));
    }
    let observed = tools.entry(id.to_owned()).or_default();
    if name.is_some() {
        observed.name = name;
    }
    if let Some(mcp) = observed.name.as_ref().and_then(KiroToolName::mcp) {
        update = update.with_mcp_tool(mcp);
    }
    if let Some(reviewed) = observed.name.as_ref().map(KiroToolName::reviewed) {
        if nessa_agent_domain::agent_execution::tools::is_valid_tool_name(&reviewed) {
            update = update.with_tool_name(reviewed);
        }
    } else if let Some(kind) = *update.kind() {
        update = update.with_tool_name(crate::tools::wire::kind_spelling(kind));
    }
    Ok(update)
}

pub(in crate::vendors::kiro) fn permission_input(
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
#[path = "../../../../tests/acp/vendors/kiro/tools/wire.rs"]
mod tests;
