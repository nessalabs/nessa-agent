//! `browser_tabs`, `browser_read`, and `browser_screenshot` on the built-in server.
//!
//! ```text
//! call ──admit──▶ ConversationService::browser_tool ──▶ envelope
//! ```
//!
//! The envelope is the tool result. A screenshot is image content. These
//! results are not cut at the text-answer cap; the bridge already capped them,
//! and the built-in line cap still applies.

use base64::Engine;
use nessa_protocol::conversation::domain::ConversationId;
use serde_json::{json, Value};
use tokio::sync::watch;

use crate::application::{AgentToolRequest, BrowserAnswer, ConversationService};
use crate::mcp_servers::infrastructure::MAX_BUILT_IN_LINE_BYTES;

const TABS: &str = "browser_tabs";
const READ: &str = "browser_read";
const SHOT: &str = "browser_screenshot";

pub(super) fn is_browser_tool(name: &str) -> bool {
    matches!(name, TABS | READ | SHOT)
}

pub(super) fn definitions() -> [Value; 3] {
    [
        json!({
            "name": TABS,
            "description": "List the in-app browser tabs this conversation may see. Each site has no query and no fragment. Tabs the conversation may not see are left out. omitted is how many visible tabs did not fit, not how many were withheld.",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "additionalProperties": false,
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "openWorldHint": false},
        }),
        json!({
            "name": READ,
            "description": "Read the text of one in-app browser tab, and a short list of elements. tab is a tab id from browser_tabs. document is the document token from the previous read of that tab. shape is page (the whole capped text) or diff (empty when the page matches the last read). The result names the site without a query or a fragment.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "tab": {"type": "string", "minLength": 1, "maxLength": 64},
                    "document": {"type": "string", "minLength": 1, "maxLength": 64},
                    "shape": {"type": "string", "enum": ["page", "diff"]},
                    "requestId": {"type": "string", "minLength": 1, "maxLength": 64},
                },
                "required": ["tab"],
                "additionalProperties": false,
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "openWorldHint": false},
        }),
        json!({
            "name": SHOT,
            "description": "Take a screenshot of one in-app browser tab. tab is a tab id from browser_tabs. document is the document token from the last read of that tab. The image fits the bridge's byte and pixel caps.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "tab": {"type": "string", "minLength": 1, "maxLength": 64},
                    "document": {"type": "string", "minLength": 1, "maxLength": 64},
                    "requestId": {"type": "string", "minLength": 1, "maxLength": 64},
                },
                "required": ["tab"],
                "additionalProperties": false,
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "openWorldHint": false},
        }),
    ]
}

pub(super) async fn run(
    service: ConversationService,
    source: ConversationId,
    call: String,
    tool: String,
    arguments: Value,
    stop: watch::Receiver<bool>,
) -> Value {
    let command = super::conversation_tools::identity(&source, &call, &tool);
    let admitted = match service
        .admit_agent_tool(
            source,
            call.clone(),
            tool.clone(),
            None,
            AgentToolRequest {
                logical: call.clone(),
                command,
            },
            stop,
        )
        .await
    {
        Ok(admitted) => admitted,
        Err(error) => return failed(&super::conversation_tools::code(error)),
    };
    match service
        .browser_tool(&admitted, &tool, &call, arguments)
        .await
    {
        Ok(BrowserAnswer::Json(value)) => text_answer(value),
        Ok(BrowserAnswer::Image { mime, bytes }) => image_answer(mime, &bytes),
        Err(code) => failed(code),
    }
}

fn text_answer(value: Value) -> Value {
    let text = serde_json::to_string(&value).unwrap_or_else(|_| "{}".to_owned());
    let envelope = json!({
        "content": [{"type": "text", "text": text}],
        "structuredContent": value,
        "isError": false,
    });
    if too_wide(&envelope) {
        failed("tool_result_too_large")
    } else {
        envelope
    }
}

fn image_answer(mime: &str, bytes: &[u8]) -> Value {
    let data = base64::engine::general_purpose::STANDARD.encode(bytes);
    let envelope = json!({
        "content": [{"type": "image", "mimeType": mime, "data": data}],
        "structuredContent": {"mime": mime, "bytes": bytes.len()},
        "isError": false,
    });
    if too_wide(&envelope) {
        failed("tool_result_too_large")
    } else {
        envelope
    }
}

fn too_wide(envelope: &Value) -> bool {
    serde_json::to_string(envelope)
        .map(|line| line.len() > MAX_BUILT_IN_LINE_BYTES)
        .unwrap_or(true)
}

fn failed(code: &str) -> Value {
    let value = json!({"error": code});
    json!({
        "content": [{"type": "text", "text": value.to_string()}],
        "structuredContent": value,
        "isError": true,
    })
}
