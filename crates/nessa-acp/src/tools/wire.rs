use super::super::fields::{identifier, string};
use crate::json_rpc::{json_fits, protocol};
use nessa_agent_domain::agent_execution::tools::{
    FileLocation, FilePath, ToolCallId, ToolCallInput, ToolCallUpdate, ToolContent, ToolKind,
    ToolStatus, MAX_TOOL_INPUT_BYTES,
};
use nessa_agent_ports::agent_execution::agents::AgentError;
use serde_json::Value;

/// Bounded display text for a structurally valid tool result Nessa cannot render.
pub(crate) const UNSUPPORTED_TOOL_CONTENT: &str = "[unsupported tool result content]";

/// The ACP `kind` spelling for `kind`. The domain category stays free of that spelling.
pub(crate) const fn kind_spelling(kind: ToolKind) -> &'static str {
    match kind {
        ToolKind::Read => "read",
        ToolKind::Edit => "edit",
        ToolKind::Search => "search",
        ToolKind::Fetch => "fetch",
        ToolKind::Execute => "execute",
        ToolKind::Think => "think",
        ToolKind::Delete => "delete",
        ToolKind::Move => "move",
        ToolKind::SwitchMode => "switch_mode",
        ToolKind::Other => "other",
    }
}

/// The category whose ACP `kind` spelling is `spelling`.
pub(crate) fn kind_from_spelling(spelling: &str) -> Option<ToolKind> {
    Some(match spelling {
        "read" => ToolKind::Read,
        "edit" => ToolKind::Edit,
        "search" => ToolKind::Search,
        "fetch" => ToolKind::Fetch,
        "execute" => ToolKind::Execute,
        "think" => ToolKind::Think,
        "delete" => ToolKind::Delete,
        "move" => ToolKind::Move,
        "switch_mode" => ToolKind::SwitchMode,
        "other" => ToolKind::Other,
        _ => return None,
    })
}

pub(crate) fn tool_call(value: &Value) -> Result<ToolCallUpdate, AgentError> {
    let id = identifier(value, "toolCallId")?.to_owned();
    let kind = value
        .get("kind")
        .map(|kind| {
            kind.as_str()
                .and_then(kind_from_spelling)
                .ok_or_else(|| protocol("unsupported tool kind"))
        })
        .transpose()?;
    let status = value
        .get("status")
        .map(|status| match status.as_str() {
            Some("pending") => Ok(ToolStatus::Pending),
            Some("in_progress") => Ok(ToolStatus::Running),
            Some("completed") => Ok(ToolStatus::Completed),
            Some("failed") => Ok(ToolStatus::Failed),
            _ => Err(protocol("invalid tool status")),
        })
        .transpose()?;
    let title = value
        .get("title")
        .map(|v| {
            v.as_str()
                .map(str::to_owned)
                .ok_or_else(|| protocol("invalid tool title"))
        })
        .transpose()?;
    let locations = value
        .get("locations")
        .map(|v| {
            v.as_array()
                .ok_or_else(|| protocol("invalid tool locations"))?
                .iter()
                .map(|location| {
                    let line = location
                        .get("line")
                        .map(|line| {
                            line.as_u64()
                                .and_then(|n| n.try_into().ok())
                                .ok_or_else(|| protocol("invalid location line"))
                        })
                        .transpose()?;
                    Ok(FileLocation::new(path(string(location, "path")?)?, line))
                })
                .collect::<Result<Vec<_>, AgentError>>()
        })
        .transpose()?;
    let content = value
        .get("content")
        .map(|v| {
            let content = v
                .as_array()
                .ok_or_else(|| protocol("invalid tool content"))?;
            let mut result = Vec::new();
            for item in content {
                match item
                    .get("type")
                    .and_then(Value::as_str)
                    .ok_or_else(|| protocol("invalid tool content type"))?
                {
                    "diff" => {
                        let old = match item.get("oldText") {
                            None | Some(Value::Null) => None,
                            Some(Value::String(text)) => Some(text.clone()),
                            _ => return Err(protocol("invalid diff old text")),
                        };
                        result.push(ToolContent::diff(
                            path(string(item, "path")?)?,
                            old,
                            item.get("newText")
                                .and_then(Value::as_str)
                                .ok_or_else(|| protocol("missing diff new text"))?
                                .to_owned(),
                        ));
                    }
                    "content" => {
                        let block = item
                            .get("content")
                            .ok_or_else(|| protocol("missing tool content block"))?;
                        match block
                            .get("type")
                            .and_then(Value::as_str)
                            .ok_or_else(|| protocol("invalid nested tool content type"))?
                        {
                            "text" => result.push(ToolContent::text(
                                block
                                    .get("text")
                                    .and_then(Value::as_str)
                                    .ok_or_else(|| protocol("invalid tool text"))?
                                    .to_owned(),
                            )),
                            _ => result.push(ToolContent::text(UNSUPPORTED_TOOL_CONTENT)),
                        }
                    }
                    _ => result.push(ToolContent::text(UNSUPPORTED_TOOL_CONTENT)),
                }
            }
            Ok::<_, AgentError>(result)
        })
        .transpose()?;
    Ok(ToolCallUpdate::new(
        ToolCallId::new(id).map_err(|error| protocol(&error.to_string()))?,
        title,
        kind,
        status,
        locations,
        content,
    ))
}

/// `update`, also carrying the call's input when the frame `value` reports
/// one: an object `rawInput` within [`MAX_TOOL_INPUT_BYTES`]. One past the
/// bound, or of another shape, is left off, never cut and never refused:
/// the input is for display, and how each harness checks it is its profile's.
pub(crate) fn attach_input(update: ToolCallUpdate, value: &Value) -> ToolCallUpdate {
    let Some(input) = value.get("rawInput").filter(|input| input.is_object()) else {
        return update;
    };
    if !json_fits(input, MAX_TOOL_INPUT_BYTES) {
        return update;
    }
    match serde_json::to_string(input)
        .ok()
        .and_then(|json| ToolCallInput::new(json).ok())
    {
        Some(input) => update.with_input(input),
        None => update,
    }
}

pub(crate) fn path(value: impl Into<String>) -> Result<FilePath, AgentError> {
    FilePath::new(value).map_err(|error| protocol(&error.to_string()))
}

pub(crate) fn attach_outcome_and_fingerprint(
    mut update: ToolCallUpdate,
    frame: &Value,
) -> ToolCallUpdate {
    if update.outcome_class().is_none() {
        let timed_out = [
            "/rawOutput/timed_out",
            "/rawOutput/timedOut",
            "/_meta/terminal_exit/timed_out",
            "/_meta/terminal_exit/timedOut",
        ]
        .into_iter()
        .any(|ptr| frame.pointer(ptr).and_then(Value::as_bool) == Some(true));
        if timed_out {
            update = update.with_outcome_class(
                nessa_agent_domain::agent_execution::tools::ToolOutcomeClass::TimedOut,
            );
        } else if let Some(code) = [
            "/rawOutput/exit_code",
            "/rawOutput/exitCode",
            "/_meta/terminal_exit/exit_code",
            "/_meta/terminal_exit/exitCode",
        ]
        .into_iter()
        .find_map(|ptr| frame.pointer(ptr).and_then(Value::as_i64))
        .and_then(|code| i32::try_from(code).ok())
        .filter(|&code| code != 0)
        {
            update = update.with_outcome_class(
                nessa_agent_domain::agent_execution::tools::ToolOutcomeClass::NonZeroExit { code },
            );
        }
    }
    let raw = frame.get("rawInput").and_then(Value::as_object);
    let raw_path = raw.and_then(|obj| {
        ["file_path", "filePath", "notebook_path", "path"]
            .into_iter()
            .find_map(|k| obj.get(k).and_then(Value::as_str).filter(|s| !s.is_empty()))
    });
    let raw_cmd = raw.and_then(|obj| {
        ["command", "cmd"]
            .into_iter()
            .find_map(|k| match obj.get(k) {
                Some(Value::String(s)) if !s.trim().is_empty() => Some(s.clone()),
                Some(Value::Array(items)) => {
                    let parts: Vec<&str> = items.iter().filter_map(Value::as_str).collect();
                    (!parts.is_empty()).then(|| parts.join(" "))
                }
                _ => None,
            })
    });
    let raw_url = raw.and_then(|obj| obj.get("url").and_then(Value::as_str));
    let keys = if let Some(args) = update.mcp_arguments() {
        serde_json::from_str::<Value>(args.as_str())
            .ok()
            .and_then(|v| v.as_object().map(|m| m.keys().cloned().collect()))
            .unwrap_or_default()
    } else if let Some(obj) = raw {
        if obj.contains_key("server") && obj.contains_key("tool") {
            obj.get("arguments")
                .and_then(Value::as_object)
                .map(|m| m.keys().cloned().collect())
                .unwrap_or_default()
        } else {
            obj.keys().cloned().collect()
        }
    } else {
        Vec::new()
    };
    nessa_agent_domain::agent_execution::tools::attach_derived_fingerprint(
        update,
        raw_path,
        raw_cmd.as_deref(),
        raw_url,
        keys,
    )
}

#[cfg(test)]
#[path = "../../tests/acp/tools/wire.rs"]
mod tests;
