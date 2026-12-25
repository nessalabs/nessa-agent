//! ```text
//! post_message ──admit──▶ checked ──agent_post──▶ SessionSnapshot::posts ──▶ view.messages
//! ```
use crate::application::{AgentToolRequest, ConversationService, POST_MESSAGE_TOOL};
use crate::mcp_servers::owner_ask::parse;
use nessa_agent_ports::agent_execution::sessions::{PostRecord, PostText};
use nessa_conversation_core::ConversationId;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::sync::watch;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Post {
    text: String,
}

pub(super) fn is_post_tool(tool: &str) -> bool {
    tool == POST_MESSAGE_TOOL
}

pub(super) fn definition() -> Value {
    json!({
        "name": POST_MESSAGE_TOOL,
        "description": format!("Post a message to the person in this chat. It is for a chat that shows only what its agent posts: your job says so if this is one. There, the rest of your turn, what you write and the tools you call, is not shown, so post what the person should read, and post nothing when there is nothing they need. It appears at once, as an ordinary message in Markdown. Post while you work if they should know something before you are done. In a turn the person wrote to that posts nothing after their message, your last reply is shown instead; a post and a last reply that says the same are not both needed. At most {} posts in one turn (too_many_posts), each at most {} bytes (post_text). In any other chat everything you write is shown already and this is refused (chat_shows_everything): just reply.", PostRecord::MAX_PER_TURN, PostText::MAX_BYTES),
        "inputSchema": {
            "type": "object",
            "properties": {
                "text": {"type": "string", "minLength": 1, "maxLength": PostText::MAX_BYTES, "description": "What to say, in Markdown."},
            },
            "required": ["text"],
            "additionalProperties": false,
        },
        "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
    })
}

pub(super) fn checked(arguments: Value) -> Result<PostText, String> {
    let Post { text } = parse(arguments)?;
    PostText::new(text).map_err(|_| "post_text".to_owned())
}

/// Checks the text, admits the turn, and records the post for it.
pub(super) async fn run(
    service: ConversationService,
    source: ConversationId,
    call: String,
    arguments: Value,
    stop: watch::Receiver<bool>,
) -> Result<Value, String> {
    let text = checked(arguments)?;
    let command = super::conversation_tools::identity(&source, &call, POST_MESSAGE_TOOL);
    let admitted = service
        .admit_agent_tool(
            source,
            call.clone(),
            POST_MESSAGE_TOOL.to_owned(),
            None,
            AgentToolRequest {
                logical: call,
                command,
            },
            stop,
        )
        .await
        .map_err(super::conversation_tools::code)?;
    service
        .agent_post(&admitted, text)
        .await
        .map_err(|error| error.code().to_owned())?;
    Ok(json!({"posted": true}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_post_says_something_within_its_bound() {
        assert_eq!(checked(json!({"text": "Done."})).unwrap().as_str(), "Done.");
        for text in [" \n".to_owned(), "x".repeat(PostText::MAX_BYTES + 1)] {
            assert_eq!(checked(json!({"text": text})).unwrap_err(), "post_text");
        }
        for arguments in [json!({}), json!({"text": "a", "chat": "b"}), json!([])] {
            assert_eq!(checked(arguments).unwrap_err(), "invalid_request");
        }
    }
}
