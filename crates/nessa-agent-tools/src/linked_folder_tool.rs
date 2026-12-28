use crate::owner_ask::{parse, supplied};
use nessa_conversation::application::{
    AgentToolRequest, ConversationService, FolderRequest, LINKED_FOLDER_TOOL,
    MAX_FOLDER_REQUEST_BYTES, MAX_FOLDER_WHY_CHARS,
};
use nessa_conversation::domain::MAX_DIRECTORY_PATH_BYTES;
use nessa_conversation_core::ConversationId;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::sync::watch;

pub(super) fn is_linked_folder_tool(tool: &str) -> bool {
    tool == LINKED_FOLDER_TOOL
}

pub(super) fn definition() -> Value {
    json!({
        "name": LINKED_FOLDER_TOOL,
        "description": "Use a folder on the person's own computer from a chat that was moved to the cloud. In any other chat it answers not_away: use your ordinary file tools there. Your own files here are a copy of the project; use this only for a folder outside it that the work needs. action ask asks the person for the folder, with why in one line; they see it in the chat, this waits up to ten minutes, and once they allow it every chat of the project may read and change files in that folder. Ask for the smallest folder that does, only after folder_not_linked, and not again once denied. action list names what is in a folder; when after is not null there is more, and complete false means that the folder holds more names than can be listed. action read answers a text file and its version; when next is not null the file goes on: read again with offset set to it. action write makes a new file, or replaces one whole when you give the version you read. action edit replaces oldText, which must be in the file exactly once, with newText, and needs the version too; prefer it to write. Changes are made in place on that computer. file_changed means somebody changed the file since: read it again. computer_unreachable means that computer is off or offline and nothing was done: go on without it and say so. outcome_unknown means a change may or may not have been made: read the file before you try again.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "action": {"type": "string", "enum": ["ask", "list", "read", "write", "edit"]},
                "path": {"type": "string", "minLength": 1, "maxLength": MAX_DIRECTORY_PATH_BYTES, "description": "The whole path on the person's computer. ~ is their home folder."},
                "why": {"type": "string", "minLength": 1, "maxLength": MAX_FOLDER_WHY_CHARS, "description": "For ask: what you need the folder for, in one line."},
                "after": {"type": "string", "minLength": 1, "maxLength": MAX_DIRECTORY_PATH_BYTES, "description": "For list: the last name of the page before."},
                "offset": {"type": "integer", "minimum": 0, "description": "For read: where to go on."},
                "version": {"type": "string", "minLength": 1, "maxLength": 64, "description": "For write and edit: the version read or the last change answered."},
                "content": {"type": "string", "maxLength": MAX_FOLDER_REQUEST_BYTES, "description": "For write: the whole file."},
                "oldText": {"type": "string", "minLength": 1, "maxLength": MAX_FOLDER_REQUEST_BYTES},
                "newText": {"type": "string", "maxLength": MAX_FOLDER_REQUEST_BYTES},
            },
            "required": ["action", "path"],
            "additionalProperties": false,
        },
        "annotations": {"readOnlyHint": false, "destructiveHint": true, "idempotentHint": false, "openWorldHint": false},
    })
}

#[derive(Clone, Copy, Deserialize)]
#[serde(try_from = "String")]
enum Action {
    Ask,
    List,
    Read,
    Write,
    Edit,
}

impl TryFrom<String> for Action {
    type Error = &'static str;
    fn try_from(name: String) -> Result<Self, Self::Error> {
        Ok(match name.as_str() {
            "ask" => Self::Ask,
            "list" => Self::List,
            "read" => Self::Read,
            "write" => Self::Write,
            "edit" => Self::Edit,
            _ => return Err("unknown action"),
        })
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct UseFolder {
    action: Action,
    path: String,
    #[serde(default, deserialize_with = "supplied")]
    why: Option<String>,
    #[serde(default, deserialize_with = "supplied")]
    after: Option<String>,
    #[serde(default, deserialize_with = "supplied")]
    offset: Option<usize>,
    #[serde(default, deserialize_with = "supplied")]
    version: Option<String>,
    #[serde(default, deserialize_with = "supplied")]
    content: Option<String>,
    #[serde(default, deserialize_with = "supplied")]
    old_text: Option<String>,
    #[serde(default, deserialize_with = "supplied")]
    new_text: Option<String>,
}

fn needed(value: Option<String>, name: &str) -> Result<String, String> {
    value.ok_or_else(|| format!("{name}_needed"))
}

fn request(asked: UseFolder) -> Result<FolderRequest, String> {
    let path = asked.path;
    Ok(match asked.action {
        Action::Ask => FolderRequest::Ask {
            path,
            why: needed(asked.why, "why")?,
        },
        Action::List => FolderRequest::List {
            path,
            after: asked.after,
        },
        Action::Read => FolderRequest::Read {
            path,
            offset: asked.offset.unwrap_or_default(),
        },
        Action::Write => FolderRequest::Write {
            path,
            content: needed(asked.content, "content")?,
            version: asked.version,
        },
        Action::Edit => FolderRequest::Edit {
            path,
            old: needed(asked.old_text, "oldText")?,
            new: needed(asked.new_text, "newText")?,
            version: needed(asked.version, "version")?,
        },
    })
}

pub(super) async fn run(
    service: ConversationService,
    source: ConversationId,
    call: String,
    arguments: Value,
    stop: watch::Receiver<bool>,
) -> Result<Value, String> {
    let request = request(parse(arguments)?)?;
    let command = super::conversation_tools::identity(&source, &call, LINKED_FOLDER_TOOL);
    let admitted = service
        .admit_agent_tool(
            source,
            call.clone(),
            LINKED_FOLDER_TOOL.to_owned(),
            None,
            AgentToolRequest {
                logical: call,
                command,
            },
            stop.clone(),
        )
        .await
        .map_err(super::conversation_tools::code)?;
    let said = service.ask_far_folder(&admitted, request, stop).await?;
    Ok(serde_json::from_str(&said).unwrap_or_else(|_| json!({"answer": said})))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_folderlink_006_a_change_names_what_it_changes() {
        let asked = |arguments| request(parse(arguments)?);
        assert_eq!(
            asked(
                json!({"action": "edit", "path": "~/a", "oldText": "a", "newText": "", "version": "v"})
            ),
            Ok(FolderRequest::Edit {
                path: "~/a".into(),
                old: "a".into(),
                new: String::new(),
                version: "v".into(),
            })
        );
        for (arguments, refusal) in [
            (
                json!({"action": "edit", "path": "a", "oldText": "a", "newText": "b"}),
                "version_needed",
            ),
            (json!({"action": "write", "path": "a"}), "content_needed"),
            (json!({"action": "ask", "path": "a"}), "why_needed"),
            (json!({"action": "delete", "path": "a"}), "invalid_request"),
            (json!({"action": "read"}), "invalid_request"),
        ] {
            assert_eq!(asked(arguments), Err(refusal.to_owned()));
        }
    }
}
