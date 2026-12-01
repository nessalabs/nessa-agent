use crate::application::agent_execution::agents::AgentError;
use crate::application::agent_execution::tools::ToolReviewInput;
use crate::domain::agent_execution::tools::ToolCallUpdate;
use crate::infrastructure::acp::fields::identifier;
use crate::infrastructure::acp::tools::wire::tool_call as acp_tool_call;
use crate::infrastructure::json_rpc::protocol;
use serde_json::Value;
use std::collections::HashMap;

const MAX_TOOLS: usize = 4096;

const MAX_TOOL_NAME_BYTES: usize = 64;

#[derive(Clone)]
pub(in crate::infrastructure::kiro_acp) struct ObservedTool {
    name: Option<String>,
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

fn tool_name(value: &Value) -> Result<Option<String>, AgentError> {
    let meta = value.pointer("/_meta/kiro");
    let Some(tool) = readable(meta.and_then(|meta| meta.get("toolName")))? else {
        return Ok(None);
    };
    Ok(Some(
        match readable(meta.and_then(|meta| meta.get("mcpServerName")))? {
            Some(server) => format!("{server}/{tool}"),
            None => tool.to_owned(),
        },
    ))
}

pub(in crate::infrastructure::kiro_acp) fn tool_call(
    value: &Value,
    tools: &mut HashMap<String, ObservedTool>,
) -> Result<ToolCallUpdate, AgentError> {
    let update = acp_tool_call(value)?;
    let id = identifier(value, "toolCallId")?;
    let name = tool_name(value)?;
    if let Some(observed) = tools.get_mut(id) {
        if name.is_some() {
            observed.name = name;
        }
        return Ok(update);
    }
    if tools.len() >= MAX_TOOLS {
        return Err(protocol("too many tool calls in one execution"));
    }
    tools.insert(id.to_owned(), ObservedTool { name });
    Ok(update)
}

pub(in crate::infrastructure::kiro_acp) fn permission_input(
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
        .ok_or_else(|| protocol("permission request names no tool Kiro announced"))?;
    Ok(ToolReviewInput {
        name,
        arguments_json: arguments.to_string(),
    })
}

#[cfg(test)]
#[path = "../../../../tests/infrastructure/kiro_acp/tools/wire.rs"]
mod tests;
