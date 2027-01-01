use crate::owner_ask::{parse, supplied};
use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_artifacts::domain::{
    ArtifactCommentLimits, CommentAuthor, CommentAuthorKind, CommentId, CommentReply, CommentText,
};
use nessa_chat_artifacts::{
    ArtifactReach, ArtifactsPage, ChatAgentSource, ChatArtifacts, CommentReader, ShownThread,
};
use nessa_chat_ports::{ChatCaller, ChatPortError};
use nessa_conversation::application::{
    AgentToolRequest, AgentToolSource, ConversationService, EDIT_ARTIFACT_TOOL,
    LIST_ARTIFACTS_TOOL, LIST_ARTIFACT_COMMENTS_TOOL, READ_ARTIFACT_TOOL,
    REPLY_TO_ARTIFACT_COMMENT_TOOL,
};
use nessa_conversation_core::ConversationId;
use nessa_docs_core::edits::{TextEdit, MAX_EDITS};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;
use tokio::sync::watch;

const ARTIFACT_ID: &str = "^[0-9a-f]{32}$";

pub(super) fn agent_source(source: &AgentToolSource) -> ChatAgentSource {
    let caller = source.caller();
    ChatAgentSource {
        caller: ChatCaller::from(&caller),
        conversation: source.conversation().clone(),
        execution: source.execution_id().clone(),
        lease: source.lease_id().clone(),
        asked_of: source.asked_of().clone(),
    }
}

pub(super) fn port_code(error: ChatPortError) -> String {
    match error {
        ChatPortError::NotFound | ChatPortError::Deleted => "not_found",
        ChatPortError::ArtifactNotFound => "artifact_not_found",
        ChatPortError::CommentTargetGone => "comment_target_gone",
        ChatPortError::CommentsFull => "comments_full",
        ChatPortError::CommentRateLimited => "comment_rate_limited",
        ChatPortError::InvalidInput => "invalid_request",
        _ => "unavailable",
    }
    .to_owned()
}

pub(super) fn is_artifact_tool(tool: &str) -> bool {
    matches!(
        tool,
        LIST_ARTIFACTS_TOOL
            | READ_ARTIFACT_TOOL
            | EDIT_ARTIFACT_TOOL
            | LIST_ARTIFACT_COMMENTS_TOOL
            | REPLY_TO_ARTIFACT_COMMENT_TOOL
    )
}

fn identity(description: &str) -> Value {
    json!({"type": "string", "minLength": 32, "maxLength": 32, "pattern": ARTIFACT_ID, "description": description})
}

pub(super) fn definitions() -> Vec<Value> {
    vec![
        json!({
            "name": LIST_ARTIFACTS_TOOL,
            "description": "List the artifacts this chat shows: each one's artifactId, name, media type, newest version, when that version was made (recordedAt, milliseconds since the Unix epoch) and how many of its comment threads are open, the most recently changed first. Use it to find a document you or the person published in an earlier turn, then read it with read_artifact or change it with edit_artifact. When next is present, call again with cursor next for older ones.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "cursor": {"type": "string", "minLength": 1, "maxLength": ArtifactsPage::MAX_CURSOR_BYTES, "description": "The next of the previous answer."},
                },
                "additionalProperties": false,
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "openWorldHint": false},
        }),
        json!({
            "name": READ_ARTIFACT_TOOL,
            "description": "Read a markdown or HTML document published in this chat, or an investigation, by its artifactId: the newest version, or the version you name. Answers its name, media type, the version read, the newest version, and as much of its text from offset as one answer holds; when next is present, call again with the same version and offset next for the rest. Refused: artifact_not_found (no such artifact or version in this chat), not_a_document, not_text (not UTF-8), too_large (over 8 MiB), bad_offset, lease_ended (your turn ended), publish_unavailable (try again).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "artifactId": identity("The artifact, as publish_file or the person's message named it."),
                    "version": {"type": "integer", "minimum": 1, "maximum": nessa_artifacts::domain::MAX_VERSIONS, "description": "The version to read. Leave it out for the newest, then name the version it answered for the next pages."},
                    "offset": {"type": "integer", "minimum": 0, "description": "The byte to start at: 0, or the next of the previous answer."},
                },
                "required": ["artifactId"],
                "additionalProperties": false,
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "openWorldHint": false},
        }),
        json!({
            "name": EDIT_ARTIFACT_TOOL,
            "description": "Change a markdown or HTML document you or the person published in this chat, by its artifactId. This is how you change a document: never publish a whole new file over one. Each edit replaces old with new; old must occur exactly once in the document as it stands after the edits before it (edit_not_found, edit_ambiguous), matched byte for byte. Edits apply to the document as it is now, so what people typed stays, also while they type; read the document again after a refusal. When you make the change for a comment thread you were asked from, pass its commentId: the new version is shown in that thread as made for it. Answers artifactId and the new version. Refused: not_a_document (its newest version is not markdown or HTML), comment_target_gone (the thread named was removed), lease_ended (your turn ended).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "artifactId": identity("The document, as publish_file answered it."),
                    "edits": {
                        "type": "array",
                        "minItems": 1,
                        "maxItems": MAX_EDITS,
                        "items": {
                            "type": "object",
                            "properties": {
                                "old": {"type": "string", "minLength": 1, "description": "Text that occurs exactly once."},
                                "new": {"type": "string", "description": "What replaces it; empty deletes it."},
                            },
                            "required": ["old", "new"],
                            "additionalProperties": false,
                        },
                    },
                    "commentId": identity("The comment thread this change is for, as the person's message or list_artifact_comments named it."),
                },
                "required": ["artifactId", "edits"],
                "additionalProperties": false,
            },
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": false, "openWorldHint": false},
        }),
        json!({
            "name": LIST_ARTIFACT_COMMENTS_TOOL,
            "description": "List the comment threads on an artifact of this chat, oldest first: each thread's commentId, the version it was made on, the passage it quotes (anchor) and whether that passage is gone from the newest version (outdated), who wrote it (person or agent), its text, whether it is resolved, how many replies it has and the newest of them; a thread too long for one answer has its text and passage cut short and cut set. When next is present, call again with cursor next for more threads. When a thread has earlier, call again with its commentId as threadId and before earlier for its older replies. Refused: artifact_not_found.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "artifactId": identity("The artifact."),
                    "cursor": {"type": "integer", "minimum": 0, "description": "The next of the previous answer."},
                    "threadId": identity("A thread whose older replies to list, with before."),
                    "before": {"type": "integer", "minimum": 0, "description": "The earlier of that thread in the previous answer."},
                },
                "required": ["artifactId"],
                "additionalProperties": false,
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "openWorldHint": false},
        }),
        json!({
            "name": REPLY_TO_ARTIFACT_COMMENT_TOOL,
            "description": "Reply to a comment thread on an artifact of this chat, as the agent, for the person who started this turn. Use it to answer a comment you were asked about or to say what you changed for it. text is at most 4 KiB. Refused: artifact_not_found, comment_target_gone (the thread or the artifact was removed), comments_full, rate_limited, lease_ended (your turn ended).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "artifactId": identity("The artifact."),
                    "commentId": identity("The thread, as list_artifact_comments or the person's message named it."),
                    "text": {"type": "string", "minLength": 1, "maxLength": ArtifactCommentLimits::MAX_TEXT_BYTES, "description": "The reply."},
                },
                "required": ["artifactId", "commentId", "text"],
                "additionalProperties": false,
            },
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": false, "openWorldHint": false},
        }),
    ]
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ReadArtifact {
    artifact_id: String,
    #[serde(default, deserialize_with = "supplied")]
    version: Option<u32>,
    #[serde(default, deserialize_with = "supplied")]
    offset: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct EditArtifact {
    artifact_id: String,
    edits: Vec<EditPair>,
    #[serde(default, deserialize_with = "supplied")]
    comment_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ListArtifacts {
    #[serde(default, deserialize_with = "supplied")]
    cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EditPair {
    old: String,
    new: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ListComments {
    artifact_id: String,
    #[serde(default, deserialize_with = "supplied")]
    cursor: Option<u64>,
    #[serde(default, deserialize_with = "supplied")]
    thread_id: Option<String>,
    #[serde(default, deserialize_with = "supplied")]
    before: Option<u64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ReplyToComment {
    artifact_id: String,
    comment_id: String,
    text: String,
}

enum Request {
    List(ListArtifacts),
    Read(ReadArtifact),
    Edit(EditArtifact),
    Comments(ListComments),
    Reply(ReplyToComment),
}

fn artifact(value: &str) -> Result<ArtifactId, String> {
    ArtifactId::parse(value).map_err(|_| "invalid_request".to_owned())
}

fn comment(value: &str) -> Result<CommentId, String> {
    CommentId::parse(value).map_err(|_| "invalid_request".to_owned())
}

pub(super) async fn run(
    service: ConversationService,
    artifacts: Option<Arc<ChatArtifacts>>,
    source: ConversationId,
    call: String,
    tool: String,
    arguments: Value,
    stop: watch::Receiver<bool>,
) -> Result<Value, String> {
    let artifacts = artifacts.ok_or_else(|| "unavailable".to_owned())?;
    let request = match tool.as_str() {
        LIST_ARTIFACTS_TOOL => Request::List(parse(arguments)?),
        READ_ARTIFACT_TOOL => Request::Read(parse(arguments)?),
        EDIT_ARTIFACT_TOOL => Request::Edit(parse(arguments)?),
        LIST_ARTIFACT_COMMENTS_TOOL => Request::Comments(parse(arguments)?),
        _ => Request::Reply(parse(arguments)?),
    };
    let command = super::conversation_tools::identity(&source, &call, &tool);
    let admitted = service
        .admit_agent_tool(
            source,
            call.clone(),
            tool,
            None,
            AgentToolRequest {
                logical: call,
                command,
            },
            stop,
        )
        .await
        .map_err(super::conversation_tools::code)?;
    let chat_source = agent_source(&admitted);
    match request {
        Request::List(list) => list_artifacts(&artifacts, &chat_source, list).await,
        Request::Read(read) => read_artifact(&artifacts, &chat_source, read).await,
        Request::Edit(edit) => {
            let artifact = artifact(&edit.artifact_id)?;
            let thread = edit.comment_id.as_deref().map(comment).transpose()?;
            let edits = edit
                .edits
                .into_iter()
                .map(|pair| TextEdit {
                    old: pair.old,
                    new: pair.new,
                })
                .collect();
            let recorded = artifacts
                .edit_artifact(chat_source, artifact, edits, thread)
                .await
                .map_err(|error| error.code().to_owned())?;
            Ok(json!({
                "artifactId": recorded.id.to_string(),
                "version": recorded.version,
            }))
        }
        Request::Comments(list) => list_comments(&artifacts, &chat_source, list).await,
        Request::Reply(reply) => {
            let artifact = artifact(&reply.artifact_id)?;
            let thread = comment(&reply.comment_id)?;
            let text = CommentText::new(reply.text).map_err(|_| "invalid_request".to_owned())?;
            let answer = artifacts
                .agent_reply_to_artifact_comment(&chat_source, artifact, thread, text)
                .await
                .map_err(port_code)?
                .ok_or_else(|| "lease_ended".to_owned())?;
            let written = answer
                .thread
                .thread
                .replies
                .last()
                .map(|reply| reply.id.to_string());
            Ok(json!({
                "artifactId": artifact.to_string(),
                "threadId": answer.thread.thread.id.to_string(),
                "commentId": written,
                "replyCount": answer.thread.thread.reply_count,
            }))
        }
    }
}

async fn list_artifacts(
    artifacts: &ChatArtifacts,
    admitted: &ChatAgentSource,
    list: ListArtifacts,
) -> Result<Value, String> {
    let after = list
        .cursor
        .as_deref()
        .map(|cursor| {
            ArtifactsPage::read_cursor(cursor).ok_or_else(|| "invalid_request".to_owned())
        })
        .transpose()?;
    let page = artifacts
        .agent_list_artifacts(admitted, after)
        .await
        .map_err(|error| error.code().to_owned())?;
    let rows: Vec<Value> = page
        .rows
        .iter()
        .map(|row| {
            json!({
                "artifactId": row.artifact.to_string(),
                "name": row.name,
                "mediaType": row.media_type,
                "newestVersion": row.newest,
                "recordedAt": row.recorded_at_ms,
                "openThreads": row.open_threads,
            })
        })
        .collect();
    let answer = |count: usize| {
        let mut value = json!({"artifacts": rows[..count]});
        let next = if count < rows.len() {
            count.checked_sub(1).map(|last| page.rows[last].cursor())
        } else {
            page.next.clone()
        };
        if let Some(next) = next {
            value["next"] = json!(next);
        }
        value
    };
    let mut count = rows.len();
    while count > 1 && !fits_answer(&answer(count)) {
        count -= 1;
    }
    Ok(answer(count))
}

async fn read_artifact(
    artifacts: &ChatArtifacts,
    admitted: &ChatAgentSource,
    read: ReadArtifact,
) -> Result<Value, String> {
    let id = artifact(&read.artifact_id)?;
    let text = artifacts
        .agent_read_artifact(admitted, id, read.version)
        .await
        .map_err(|error| error.code().to_owned())?;
    let base = json!({
        "artifactId": text.artifact.to_string(),
        "version": text.version,
        "newestVersion": text.newest,
        "name": text.name,
        "mediaType": text.media_type,
    });
    super::conversation_tools::read_page_into(&text.text, read.offset.unwrap_or(0), &base)
}

fn author(author: &CommentAuthor) -> &'static str {
    match author.kind {
        CommentAuthorKind::Person if author.app().is_some() => "plugin",
        CommentAuthorKind::Person => "person",
        CommentAuthorKind::Agent => "agent",
    }
}

fn reply_value(reply: &CommentReply) -> Value {
    json!({
        "commentId": reply.id.to_string(),
        "by": author(&reply.author),
        "text": reply.text.as_str(),
    })
}

fn thread_value(shown: &ShownThread, replies: &[CommentReply], earlier: Option<u64>) -> Value {
    let thread = &shown.thread;
    let mut value = json!({
        "commentId": thread.id.to_string(),
        "version": thread.version,
        "by": author(&thread.author),
        "text": thread.text.as_str(),
        "resolved": thread.resolved,
        "replyCount": thread.reply_count,
        "replies": replies.iter().map(reply_value).collect::<Vec<_>>(),
    });
    if let Some(anchor) = &thread.anchor {
        value["anchor"] =
            json!({"quote": anchor.quote(), "prefix": anchor.prefix(), "suffix": anchor.suffix()});
        value["outdated"] = json!(shown.outdated);
    }
    if let Some(earlier) = earlier {
        value["earlier"] = json!(earlier);
    }
    value
}

fn fitted_thread(shown: &ShownThread) -> Value {
    let replies = &shown.thread.replies;
    let fits = |kept: usize| {
        let from = replies.len() - kept;
        let earlier = (from > 0 || shown.thread.earlier().is_some()).then(|| {
            replies
                .get(from)
                .map_or(ArtifactCommentLimits::PAST_NEWEST, |reply| reply.position)
        });
        thread_value(shown, &replies[from..], earlier)
    };
    let mut kept = replies.len();
    while kept > 0 && !fits_alone(&fits(kept)) {
        kept -= 1;
    }
    let mut value = fits(kept);
    let mut keep = MAX_THREAD_CHARS;
    while !fits_alone(&value) && keep > 0 {
        keep /= 2;
        value = cut(fits(0), keep);
    }
    value
}

fn fits_answer(answer: &Value) -> bool {
    super::conversation_tools::fits(answer)
}

fn fits_alone(thread: &Value) -> bool {
    fits_answer(&json!({
        "artifactId": "0".repeat(ArtifactId::TEXT_BYTES),
        "threads": [thread],
        "next": u64::MAX,
    }))
}

const MAX_THREAD_CHARS: usize = ArtifactCommentLimits::MAX_TEXT_BYTES;

fn cut(mut value: Value, keep: usize) -> Value {
    let shorten = |field: &mut Value| {
        if let Some(text) = field.as_str() {
            *field = json!(text.chars().take(keep).collect::<String>());
        }
    };
    shorten(&mut value["text"]);
    if let Some(anchor) = value.get_mut("anchor").and_then(Value::as_object_mut) {
        anchor.values_mut().for_each(shorten);
    }
    value["cut"] = json!(true);
    value
}

async fn list_comments(
    artifacts: &ChatArtifacts,
    admitted: &ChatAgentSource,
    list: ListComments,
) -> Result<Value, String> {
    let id = artifact(&list.artifact_id)?;
    let conversation = admitted.conversation.clone();
    if let Some(thread) = list.thread_id.as_deref() {
        if list.cursor.is_some() {
            return Err("invalid_request".to_owned());
        }
        let thread = comment(thread)?;
        let page = artifacts
            .artifact_replies(
                ArtifactReach::Chat(conversation, CommentReader::Checked),
                admitted.caller.clone(),
                id,
                thread,
                list.before.unwrap_or(ArtifactCommentLimits::PAST_NEWEST),
            )
            .await
            .map_err(port_code)?
            .page;
        let replies = &page.replies;
        let answer = |kept: usize| {
            let from = replies.len() - kept;
            let mut value = json!({
                "artifactId": id.to_string(),
                "threadId": thread.to_string(),
                "replies": replies[from..].iter().map(reply_value).collect::<Vec<_>>(),
            });
            let earlier = if from > 0 {
                Some(
                    replies
                        .get(from)
                        .map_or(ArtifactCommentLimits::PAST_NEWEST, |reply| reply.position),
                )
            } else {
                page.earlier
            };
            if let Some(earlier) = earlier {
                value["earlier"] = json!(earlier);
            }
            value
        };
        let mut kept = replies.len();
        while kept > 0 && !fits_answer(&answer(kept)) {
            kept -= 1;
        }
        return Ok(answer(kept));
    }
    if list.before.is_some() {
        return Err("invalid_request".to_owned());
    }
    let view = artifacts
        .artifact_comments(
            ArtifactReach::Chat(conversation, CommentReader::Checked),
            admitted.caller.clone(),
            id,
            list.cursor,
        )
        .await
        .map_err(port_code)?;
    let threads: Vec<Value> = view.threads.iter().map(fitted_thread).collect();
    let answer = |count: usize| {
        let mut value = json!({
            "artifactId": id.to_string(),
            "threads": threads[..count],
        });
        let next = if count < threads.len() {
            count
                .checked_sub(1)
                .map(|last| view.threads[last].thread.position)
                .or(list.cursor)
        } else {
            view.next
        };
        if let Some(next) = next {
            value["next"] = json!(next);
        }
        value
    };
    let mut count = threads.len();
    while count > 1 && !fits_answer(&answer(count)) {
        count -= 1;
    }
    Ok(answer(count))
}

#[cfg(test)]
#[path = "../tests/mcp_servers/artifact_tools.rs"]
mod tests;
