use super::prompt_content::json_string_bytes;
use nessa_agent_domain::agent_execution::prompts::{UserMessage, ViewId, ViewPress};
use serde_json::json;

const PRESS_ENTRY_SYNTAX: &str = r#"{"viewId":"","revision":4294967295,"action":"","message":""}"#;

pub(super) const PRESS_PREAMBLE: &str = "The person pressed this button of a view you showed; the message that follows is the answer that button gives. When `message` is there, the person changed your message to those exact words: use them, and not your own. Change the view with show_view, or end it there once what it asked is settled:\n";

pub(super) fn press_text(message: &UserMessage) -> Option<String> {
    let press = message.press()?;
    let mut entry = json!({
        "viewId": press.view().to_string(),
        "revision": press.version().revision(),
        "action": press.action(),
    });
    if let Some(words) = press.words() {
        entry["message"] = words.into();
    }
    Some(format!("{PRESS_PREAMBLE}{entry}"))
}

pub(super) const PRESS_TEXT_BYTES: u64 = (json_string_bytes(PRESS_PREAMBLE) - 2)
    + (json_string_bytes(PRESS_ENTRY_SYNTAX) - 2)
    + ViewId::TEXT_BYTES as u64
    + ViewPress::MAX_ACTION_BYTES as u64;
