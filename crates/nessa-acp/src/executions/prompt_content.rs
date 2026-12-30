//! A user message as ACP content blocks: how large they will be, where the
//! bytes behind the images come from, and the blocks themselves.
//!
//! ```text
//! admission ──► fits_one_frame            (sizes only; nothing is read)
//! session   ──► read_images ──► ImageBlocks ──► worker ──► content_blocks
//!                  │                 │
//!                  │                 └── the session's in-flight byte budget,
//!                  │                     taken before the read, given back
//!                  │                     once these bytes are a frame
//!                  └── UserImageSource, bounded, abandoned on close
//! ```
//!
//! Arrows are calls in the order they happen. The read runs on the calling
//! task, never on the worker: the worker is the only task that polls close,
//! deadlines, consumer loss, and the agent's output, so nothing it awaits may
//! depend on an injected source. The worker receives blocks that are already
//! verified and encoded.
//!
//! Encoded image bytes travel in the command queue, so a session bounds how
//! many of them may be waiting there at once; see [`encoded_image_bytes`] and
//! `AcpConfig::images`.
use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_agent_domain::agent_execution::prompts::{
    ArtifactShown, CarriedHistory, ImageReference, MessageSender, NoteAuthor, UserMessage,
};
use nessa_agent_ports::agent_execution::{
    agents::AgentError,
    providers::{ImageInputRefusal, UserImageError, UserImageSource},
};
use nessa_types::app_identity::MAX_EXTENSION_APP_ID_BYTES;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    future::{poll_fn, Future},
    panic::{catch_unwind, AssertUnwindSafe},
    pin::pin,
    task::Poll,
    time::Duration,
};
use tokio::sync::OwnedSemaphorePermit;

/// Longest wait for every image of one message together.
///
/// A source reads local storage, where ten mebibytes take milliseconds, so ten
/// seconds is already a failure rather than a slow success. The bound is fixed
/// rather than configured because no caller has a reason to wait longer, and it
/// applies whether or not the execution itself has a timeout: a read is not
/// part of the agent's run and must never be unbounded because the run is.
/// A shorter execution or steering deadline shortens it further.
pub(crate) const IMAGE_READ_TIMEOUT: Duration = Duration::from_secs(10);

/// Bytes allowed for everything in a request that is not the message: the
/// JSON-RPC envelope, the method, the session identifier (at most 256 bytes,
/// each of which JSON may escape to six), and steering metadata.
const REQUEST_ALLOWANCE_BYTES: u64 = 2048;
/// `{"type":"text","text":}` and the comma after it.
const TEXT_BLOCK_BYTES: u64 = 24;
/// `{"type":"image","mimeType":"","data":""}`, the comma after it, and the
/// media type, generously.
const IMAGE_BLOCK_BYTES: u64 = 64;
/// `{"type":"resource_link","uri":"","name":""}` and the comma after it. The
/// URI and the name are measured for real, because both come from a path whose
/// length is the caller's.
const RESOURCE_LINK_BLOCK_BYTES: u64 = 48;

/// Image blocks ready to send, in the message's attachment order. Each was
/// read, checked against its reference, and encoded before this existed.
///
/// The value also carries this message's share of its session's in-flight
/// image budget. The share is taken before the first byte is read and is given
/// back when the blocks have become a frame, or as soon as they are dropped.
pub(crate) struct ImageBlocks {
    blocks: Vec<Value>,
    charge: Option<OwnedSemaphorePermit>,
}
impl ImageBlocks {
    /// The blocks of a message that refers to no image. Nothing is charged for
    /// a message that carries no bytes.
    pub(crate) fn none() -> Self {
        Self {
            blocks: Vec::new(),
            charge: None,
        }
    }
    /// The same blocks, holding `charge` until it is taken or dropped.
    pub(crate) fn charged(mut self, charge: Option<OwnedSemaphorePermit>) -> Self {
        self.charge = charge;
        self
    }
    /// Hand the budget share to the caller, which holds it until these bytes
    /// have been written as a frame.
    pub(crate) fn take_charge(&mut self) -> Option<OwnedSemaphorePermit> {
        self.charge.take()
    }
}

/// How many bytes `message`'s images occupy once base64 has grown them by a
/// third: what one message costs the session's in-flight image budget.
///
/// A message admitted by [`fits_one_frame`] always fits one frame, so this is
/// never larger than the configured frame size.
pub(crate) fn encoded_image_bytes(message: &UserMessage) -> u32 {
    let bytes: u64 = message
        .images()
        .iter()
        .map(|image| image.size().div_ceil(3) * 4)
        .sum();
    u32::try_from(bytes).unwrap_or(u32::MAX)
}

/// Refuse a message that cannot fit one frame of `max_frame_bytes` once its
/// text is JSON and its images are base64. Only lengths are used; nothing is
/// read or encoded. The figure is the exact size of the content blocks plus a
/// fixed allowance for the request around them, so a message within about two
/// kibibytes of the limit may be refused although it would have fit; one that
/// passes always fits.
pub(crate) fn fits_one_frame(
    message: &UserMessage,
    max_frame_bytes: usize,
) -> Result<(), AgentError> {
    let text = message.text().map_or(0, |text| {
        TEXT_BLOCK_BYTES + json_string_bytes(text.as_str())
    });
    let images: u64 = message
        .images()
        .iter()
        .map(|image| IMAGE_BLOCK_BYTES + image.size().div_ceil(3) * 4)
        .sum();
    let files: u64 = message
        .files()
        .iter()
        .map(|file| {
            RESOURCE_LINK_BLOCK_BYTES
                + json_string_bytes(&file_uri(file.path()))
                + json_string_bytes(&markdown_label(file.name()))
        })
        .sum();
    let context = app_model_context_text(message)
        .map_or(0, |context| TEXT_BLOCK_BYTES + json_string_bytes(&context));
    let rules =
        project_rules_text(message).map_or(0, |rules| TEXT_BLOCK_BYTES + json_string_bytes(&rules));
    let notes = notes_text(message).map_or(0, |notes| TEXT_BLOCK_BYTES + json_string_bytes(&notes));
    let agent =
        origin_text(message).map_or(0, |origin| TEXT_BLOCK_BYTES + json_string_bytes(&origin));
    let history =
        history_text(message).map_or(0, |history| TEXT_BLOCK_BYTES + json_string_bytes(&history));
    let artifact = artifact_text(message).map_or(0, |artifact| {
        let unresolved = if message.artifact_shown().is_none() {
            ARTIFACT_SHOWN_BYTES
        } else {
            0
        };
        TEXT_BLOCK_BYTES + json_string_bytes(&artifact) + unresolved
    });
    let press = press_text(message).map_or(0, |press| TEXT_BLOCK_BYTES + json_string_bytes(&press));
    let person_words =
        person_words_text(message).map_or(0, |words| TEXT_BLOCK_BYTES + json_string_bytes(&words));
    let uploads = message.uploads().len() as u64
        * (RESOURCE_LINK_BLOCK_BYTES
            + 6 * 3 * nessa_agent_domain::agent_execution::prompts::LinkedFile::MAX_PATH_BYTES as u64
            + 6 * nessa_agent_domain::agent_execution::prompts::UploadedFileReference::MAX_NAME_BYTES
                as u64);
    let encoded_bytes = REQUEST_ALLOWANCE_BYTES
        + history
        + context
        + rules
        + notes
        + agent
        + artifact
        + press
        + person_words
        + text
        + images
        + files
        + uploads;
    let max_bytes = max_frame_bytes as u64;
    if encoded_bytes > max_bytes {
        return Err(AgentError::MessageTooLarge {
            encoded_bytes,
            max_bytes,
        });
    }
    Ok(())
}

/// What every file link's URI begins with, ahead of its percent-encoded path.
const FILE_URI_SCHEME: &str = "file://";

/// What the model is told before the contexts apps gave it.
const APP_CONTEXT_PREAMBLE: &str =
    "Context from MCP apps in this conversation, given by the apps and not written by the person:\n";

/// The one text block that carries `message`'s app contexts, or `None` when
/// it carries none: [`APP_CONTEXT_PREAMBLE`], then the contexts as one JSON
/// array of `{server, tool, toolCallId, text?, structuredContent?}`.
///
/// Written as JSON: every string a JSON string, so nothing an app writes can
/// close the block or pass for the preamble or another app's entry
/// (`an_apps_context_cannot_close_its_block_or_pass_for_another`). The
/// structured content goes in as the text
/// [`AppModelContext`](nessa_agent_domain::agent_execution::prompts::AppModelContext)
/// holds — one JSON value, which that value object checked and is the one
/// judge of — and is not parsed again here. A text block is the one prompt
/// content kind the ACP specification requires every agent to accept, which
/// is why Claude, Codex and OpenCode, all spoken to through this adapter,
/// are given it alike.
fn app_model_context_text(message: &UserMessage) -> Option<String> {
    if message.app_model_context().is_empty() {
        return None;
    }
    let string = |text: &str| Value::from(text).to_string();
    let entries: Vec<String> = message
        .app_model_context()
        .iter()
        .map(|context| {
            let app = context.app();
            let mut entry = format!(
                "{{\"server\":{},\"tool\":{},\"toolCallId\":{}",
                string(app.tool().server()),
                string(app.tool().tool()),
                string(app.tool_id().as_str()),
            );
            if let Some(text) = context.text() {
                entry.push_str(&format!(",\"text\":{}", string(text)));
            }
            if let Some(structured) = context.structured_content() {
                entry.push_str(&format!(",\"structuredContent\":{structured}"));
            }
            entry.push('}');
            entry
        })
        .collect();
    Some(format!("{APP_CONTEXT_PREAMBLE}[{}]", entries.join(",")))
}

const PROJECT_RULES_PREAMBLE: &str = "Confirmed rules for this project (follow them without asking; when an assumption in ask_owner rests on one, set basis to \"rule\" with rule: {\"id\", \"rev\"}):\n";

fn project_rules_text(message: &UserMessage) -> Option<String> {
    if message.project_rules().is_empty() {
        return None;
    }
    let string = |text: &str| Value::from(text).to_string();
    let entries: Vec<String> = message
        .project_rules()
        .iter()
        .map(|rule| {
            format!(
                "{{\"id\":{},\"rev\":{},\"text\":{}}}",
                string(rule.id()),
                rule.rev(),
                string(rule.text()),
            )
        })
        .collect();
    Some(format!("{PROJECT_RULES_PREAMBLE}[{}]", entries.join(",")))
}

/// What the model is told before the notes a turn takes.
const NOTES_PREAMBLE: &str = "Notes left in this conversation and not yet given to you, each by the owner, someone it is shared with, or an agent in another turn. These were left separately from the message that follows. A note with `about` was relayed by the host for its author, and its kind and key name what it is about; the kind `nessa` is Nessa itself telling you something:\n";

/// The one text block that carries the notes `message` takes, or `None` when
/// it takes none: [`NOTES_PREAMBLE`], then the notes as one JSON array of
/// `{author, surface, about?, text}` in the order they were left, `author`
/// being `"owner"`, `"grant"`, or `"agent"`, and `about` `{kind, key}` from
/// the note's host mark.
///
/// Written as JSON, as [`app_model_context_text`] is and for the same
/// reason: nothing a note says can close the block or pass for the preamble,
/// another note, or the person's own message.
fn notes_text(message: &UserMessage) -> Option<String> {
    if message.notes().is_empty() {
        return None;
    }
    let string = |text: &str| Value::from(text).to_string();
    let entries: Vec<String> = message
        .notes()
        .iter()
        .map(|note| {
            let about = note.subject().map_or(String::new(), |(kind, key)| {
                format!(
                    "\"about\":{{\"kind\":{},\"key\":{}}},",
                    string(kind),
                    string(key)
                )
            });
            format!(
                "{{\"author\":{},\"surface\":{},{about}\"text\":{}}}",
                string(match note.author() {
                    NoteAuthor::Owner => "owner",
                    NoteAuthor::Grant => "grant",
                    NoteAuthor::Agent => "agent",
                }),
                string(note.surface()),
                string(note.text()),
            )
        })
        .collect();
    Some(format!("{NOTES_PREAMBLE}[{}]", entries.join(",")))
}

const ARTIFACT_ENTRY_SYNTAX: &str = r#"{"artifactId":"","version":200,"name":"","mediaType":"","newestVersion":200,"quote":"","commentId":""}"#;

const ARTIFACT_SHOWN_SYNTAX: &str = r#","name":"","mediaType":"","newestVersion":200"#;

const ARTIFACT_SHOWN_BYTES: u64 = (json_string_bytes(ARTIFACT_SHOWN_SYNTAX) - 2)
    + 7 * (nessa_agent_ports::agent_execution::sessions::ArtifactName::MAX_BYTES
        + nessa_agent_domain::common::value_objects::MediaType::MAX_BYTES) as u64;

const ARTIFACT_PREAMBLE: &str = "The person asks about this artifact of the conversation, as the conversation lists it now. Read it with read_artifact, see its comments with list_artifact_comments, and change a markdown or HTML document with edit_artifact, never by publishing a whole new file over it. commentId means the person asked from that comment thread: pass it to edit_artifact for a change you make for it, and when you are done, reply in the thread with reply_to_artifact_comment, saying in a line or two what you changed or answering the question; your reply in the chat is then one line, since the thread holds the answer. removed means it was deleted and can no longer be read:\n";

fn artifact_text(message: &UserMessage) -> Option<String> {
    let ask = message.artifact()?;
    let mut entry = json!({
        "artifactId": ask.artifact().to_string(),
        "version": ask.version(),
    });
    match message.artifact_shown() {
        Some(ArtifactShown::Listed {
            name,
            media_type,
            newest,
        }) => {
            entry["name"] = json!(name.as_ref());
            entry["mediaType"] = json!(media_type.as_ref());
            entry["newestVersion"] = json!(newest);
        }
        Some(ArtifactShown::Removed) => entry["removed"] = json!(true),
        None => {}
    }
    if let Some(quote) = ask.quote() {
        entry["quote"] = json!(quote);
    }
    if let Some(comment) = ask.comment() {
        entry["commentId"] = json!(comment);
    }
    Some(format!("{ARTIFACT_PREAMBLE}{entry}"))
}

const PRESS_ENTRY_SYNTAX: &str = r#"{"viewId":"","revision":4294967295,"action":""}"#;

const PRESS_PREAMBLE: &str = "The person pressed this button of a view you showed with show_view; the message that follows is the answer you gave that button. Change the view, or end it once what it asked is settled:\n";

fn press_text(message: &UserMessage) -> Option<String> {
    let press = message.press()?;
    let entry = json!({
        "viewId": press.view().to_string(),
        "revision": press.version().revision(),
        "action": press.action(),
    });
    Some(format!("{PRESS_PREAMBLE}{entry}"))
}

const AGENT_ORIGIN_PREAMBLE: &str = "Agent-authored input (source identity, not owner authority): ";
const PLUGIN_ORIGIN_PREAMBLE: &str =
    "Plugin-authored input (an installed plugin sent this; the person did not write it): ";
const PLUGIN_SOURCE_SYNTAX: &str = r#"{"plugin":""}"#;
const AGENT_SOURCE_SYNTAX: &str = r#"{"conversationId":"","executionId":""}"#;

/// Keep the verified origin separate from the words that came with it, so
/// the next model sees that another turn's agent, or a plugin, wrote them.
fn origin_text(message: &UserMessage) -> Option<String> {
    match message.sender() {
        MessageSender::Agent(source) => Some(format!(
            "{AGENT_ORIGIN_PREAMBLE}{}",
            json!({
                "conversationId": source.conversation(),
                "executionId": source.execution().as_str(),
            })
        )),
        MessageSender::Plugin(plugin) => Some(format!(
            "{PLUGIN_ORIGIN_PREAMBLE}{}",
            json!({ "plugin": plugin.as_str() })
        )),
        MessageSender::Person | MessageSender::Internal | MessageSender::App(_) => None,
    }
}

const PERSON_WORDS_PREAMBLE: &str = "What the person wrote in the sending agent's own conversation, copied by Nessa word for word and attached by that agent, which chose these messages and could not change them. turn is where each was written. Where the agent's message below and these differ on what the person wants, these are the person's words:\n";
const PERSON_WORDS_ENTRY_SYNTAX: &str = r#"{"turn":"","text":""}"#;

fn person_words_text(message: &UserMessage) -> Option<String> {
    if message.person_words().is_empty() {
        return None;
    }
    let entries: Vec<String> = message
        .person_words()
        .iter()
        .map(|words| {
            format!(
                "{{\"turn\":{},\"text\":{}}}",
                Value::from(words.turn().as_str()),
                Value::from(words.text())
            )
        })
        .collect();
    Some(format!("{PERSON_WORDS_PREAMBLE}[{}]", entries.join(",")))
}

/// What the model is told before the earlier turns a turn after a fork, a
/// switch, or a session restart is given.
const HISTORY_PREAMBLE: &str = "Earlier turns of this conversation, which this session has not seen: the conversation was forked from another one, switched from another agent or model, or restarted in a fresh session. Each records an earlier input and its final agent reply, oldest first, as context separate from the current message. An agent field identifies the source that wrote said, and a plugin field the installed plugin that did; neither carries owner authority. omittedTurns counts older turns left out:\n";

/// The one text block that carries the earlier turns `message` is given, or
/// `None` when it is given none: [`HISTORY_PREAMBLE`], then one JSON object
/// `{omittedTurns, turns: [{said?, reply?, agent?, plugin?}]}`.
///
/// Written as JSON, as [`notes_text`] is and for the same reason: nothing a
/// turn said can close the block or pass for the person's own message.
fn history_text(message: &UserMessage) -> Option<String> {
    let history = message.history()?;
    let string = |text: &str| Value::from(text).to_string();
    let turns: Vec<String> = history
        .turns()
        .iter()
        .map(|turn| {
            let mut parts = Vec::with_capacity(3);
            if let Some(source) = turn.agent_source() {
                parts.push(format!(
                    "\"agent\":{}",
                    json!({
                        "conversationId": source.conversation(),
                        "executionId": source.execution().as_str(),
                    })
                ));
            }
            if let Some(plugin) = turn.plugin() {
                parts.push(format!("\"plugin\":{}", string(plugin.as_str())));
            }
            if let Some(said) = turn.said() {
                parts.push(format!("\"said\":{}", string(said)));
            }
            if let Some(reply) = turn.reply() {
                parts.push(format!("\"reply\":{}", string(reply)));
            }
            format!("{{{}}}", parts.join(","))
        })
        .collect();
    Some(format!(
        "{HISTORY_PREAMBLE}{{\"omittedTurns\":{},\"turns\":[{}]}}",
        history.omitted(),
        turns.join(",")
    ))
}

/// The history block's syntax around its turns, with the largest count of
/// omitted turns: [`history_text`]'s object keys, quotes and brackets.
const HISTORY_SYNTAX: &str = r#"{"omittedTurns":4294967295,"turns":[]}"#;
/// One turn's entry in the history block with both parts present and empty.
const HISTORY_TURN_SYNTAX: &str =
    r#"{"agent":{"conversationId":"","executionId":""},"said":"","reply":""}"#;
const HISTORY_PLUGIN_TURN_SYNTAX: &str = r#"{"plugin":"","said":"","reply":""}"#;

/// One note's entry in the notes block with its surface, about and text empty
/// and the longer author: the keys, quotes, and braces [`notes_text`] writes
/// around what the note says.
const NOTE_ENTRY_SYNTAX: &str =
    r#"{"author":"owner","surface":"","about":{"kind":"","key":""},"text":""}"#;

/// Length of `text` as a JSON string, quotes included, as `serde_json` writes
/// it: `"` and `\` and the five short escapes take two bytes, every other
/// control character six, and everything else is copied.
const fn json_string_bytes(text: &str) -> u64 {
    let bytes = text.as_bytes();
    let mut length = 2;
    let mut index = 0;
    while index < bytes.len() {
        length += match bytes[index] {
            b'"' | b'\\' | 0x08 | 0x09 | 0x0a | 0x0c | 0x0d => 2,
            0x00..=0x1f => 6,
            _ => 1,
        };
        index += 1;
    }
    length
}

const HISTORY_PLUGIN_TURN_BYTES: u64 =
    json_string_bytes(HISTORY_PLUGIN_TURN_SYNTAX) - 2 + MAX_EXTENSION_APP_ID_BYTES as u64;
const HISTORY_TURN_BYTES: u64 =
    if json_string_bytes(HISTORY_TURN_SYNTAX) - 2 > HISTORY_PLUGIN_TURN_BYTES {
        json_string_bytes(HISTORY_TURN_SYNTAX) - 2
    } else {
        HISTORY_PLUGIN_TURN_BYTES
    };
const AGENT_ORIGIN_BYTES: u64 =
    json_string_bytes(AGENT_ORIGIN_PREAMBLE) + json_string_bytes(AGENT_SOURCE_SYNTAX) - 4;
const PLUGIN_ORIGIN_BYTES: u64 = json_string_bytes(PLUGIN_ORIGIN_PREAMBLE)
    + json_string_bytes(PLUGIN_SOURCE_SYNTAX)
    + MAX_EXTENSION_APP_ID_BYTES as u64
    - 4;
const ORIGIN_BYTES: u64 = if AGENT_ORIGIN_BYTES > PLUGIN_ORIGIN_BYTES {
    AGENT_ORIGIN_BYTES
} else {
    PLUGIN_ORIGIN_BYTES
};

/// One app's entry in the context block with every string empty and both
/// parts present: the keys, quotes, and braces [`app_model_context_text`]
/// writes around what the app and its context say.
const APP_CONTEXT_ENTRY_SYNTAX: &str =
    r#"{"server":"","tool":"","toolCallId":"","text":"","structuredContent":}"#;

/// The bytes of the largest message's frame that are not its content, as
/// [`fits_one_frame`] measures them: [`REQUEST_ALLOWANCE_BYTES`]; the message
/// text's block, the app-context block and the notes block, each
/// [`TEXT_BLOCK_BYTES`] and its string's quotes; the app-context block's
/// [`APP_CONTEXT_PREAMBLE`] and brackets, and
/// [`UserMessage::MAX_APP_MODEL_CONTEXTS`] entries'
/// [`APP_CONTEXT_ENTRY_SYNTAX`] and the commas between them, all escaped once
/// into the block's string; the notes block's [`NOTES_PREAMBLE`] and
/// brackets, and [`UserMessage::MAX_NOTES`] entries' [`NOTE_ENTRY_SYNTAX`] and
/// the commas between them, escaped the same way; the history block's own
/// text block, [`HISTORY_PREAMBLE`], [`HISTORY_SYNTAX`], and
/// [`CarriedHistory::MAX_TURNS`] entries' [`HISTORY_TURN_BYTES`] and the
/// commas between them, escaped the same way; the current input's optional
/// origin block, the larger of an agent's and a plugin's, with its syntax;
/// [`UserMessage::MAX_IMAGES`] image blocks; and
/// [`UserMessage::MAX_FILES`] resource links, each with its URI's quotes and
/// [`FILE_URI_SCHEME`] and its label's quotes.
///
/// Content is everything a message's sender chooses, and the notes the turn
/// takes: the text, each image's base64, each app's server, tool, tool call,
/// text and structured content, each file's path and name, and each note's
/// surface, about kind and key, and text, and each carried turn's text and agent identity, as well
/// as the current input's agent identity, and an asked artifact's quote,
/// name and media type, with whatever escaping they take. A host
/// adds its own bound on those to this to know the largest frame it can be
/// asked to write (`largest_message_syntax_is_what_the_frame_figure_adds_to_its_content`).
pub(crate) const LARGEST_MESSAGE_SYNTAX_BYTES: u64 = REQUEST_ALLOWANCE_BYTES
    + 3 * (TEXT_BLOCK_BYTES + 2)
    + (json_string_bytes(APP_CONTEXT_PREAMBLE) - 2)
    + 2
    + UserMessage::MAX_APP_MODEL_CONTEXTS as u64
        * (json_string_bytes(APP_CONTEXT_ENTRY_SYNTAX) - 2)
    + (UserMessage::MAX_APP_MODEL_CONTEXTS as u64 - 1)
    + (json_string_bytes(NOTES_PREAMBLE) - 2)
    + 2
    + UserMessage::MAX_NOTES as u64 * (json_string_bytes(NOTE_ENTRY_SYNTAX) - 2)
    + (UserMessage::MAX_NOTES as u64 - 1)
    + (TEXT_BLOCK_BYTES + 2)
    + (json_string_bytes(HISTORY_PREAMBLE) - 2)
    + (json_string_bytes(HISTORY_SYNTAX) - 2)
    + CarriedHistory::MAX_TURNS as u64 * HISTORY_TURN_BYTES
    + (CarriedHistory::MAX_TURNS as u64 - 1)
    + (TEXT_BLOCK_BYTES + 2)
    + ORIGIN_BYTES
    + (TEXT_BLOCK_BYTES + 2)
    + (json_string_bytes(ARTIFACT_PREAMBLE) - 2)
    + (json_string_bytes(ARTIFACT_ENTRY_SYNTAX) - 2)
    + 2 * nessa_agent_domain::agent_execution::prompts::ArtifactId::TEXT_BYTES as u64
    + (TEXT_BLOCK_BYTES + 2)
    + (json_string_bytes(PRESS_PREAMBLE) - 2)
    + (json_string_bytes(PRESS_ENTRY_SYNTAX) - 2)
    + nessa_agent_domain::agent_execution::prompts::ViewId::TEXT_BYTES as u64
    + nessa_agent_domain::agent_execution::prompts::ViewPress::MAX_ACTION_BYTES as u64
    + (TEXT_BLOCK_BYTES + 2)
    + (json_string_bytes(PERSON_WORDS_PREAMBLE) - 2)
    + 2
    + UserMessage::MAX_PERSON_WORDS as u64 * (json_string_bytes(PERSON_WORDS_ENTRY_SYNTAX) - 2)
    + (UserMessage::MAX_PERSON_WORDS as u64 - 1)
    + UserMessage::MAX_IMAGES as u64 * IMAGE_BLOCK_BYTES
    + UserMessage::MAX_FILES as u64
        * (RESOURCE_LINK_BLOCK_BYTES + json_string_bytes(FILE_URI_SCHEME) + 2);

/// Read, verify, and encode every image `message` refers to.
///
/// `limit` bounds the whole read and `stopped` abandons it: the caller passes
/// a future that resolves when its context is closing or its worker is gone.
/// Both drop the source's future where it stands. A message without images
/// answers at once and touches neither.
///
/// # Errors
///
/// - [`ImageInputRefusal::NotOffered`] without a `source`: this process has
///   nowhere to read bytes from, so the binding carries no image at all.
/// - [`AgentError::Closed`] when `stopped` resolves first.
/// - [`UserImageError::Unavailable`] when `limit_passed` resolves first or the
///   source panics; the source's own error otherwise.
/// - [`UserImageError::Mismatch`] when the bytes are not the referenced ones.
pub(crate) async fn read_images(
    source: Option<&dyn UserImageSource>,
    message: &UserMessage,
    limit_passed: impl Future<Output = ()>,
    stopped: impl Future<Output = ()>,
) -> Result<ImageBlocks, AgentError> {
    if message.images().is_empty() {
        return Ok(ImageBlocks::none());
    }
    let source = source.ok_or(AgentError::ImageInputRefused(ImageInputRefusal::NotOffered))?;
    tokio::select! { biased;
        () = stopped => Err(AgentError::Closed),
        () = limit_passed => Err(AgentError::UserImage(UserImageError::Unavailable)),
        blocks = read_all(source, message.images()) => blocks.map_err(AgentError::UserImage),
    }
}

async fn read_all(
    source: &dyn UserImageSource,
    images: &[ImageReference],
) -> Result<ImageBlocks, UserImageError> {
    let mut blocks = Vec::with_capacity(images.len());
    for image in images {
        let bytes = read_one(source, *image).await?;
        if bytes.len() as u64 != image.size() {
            return Err(UserImageError::Mismatch);
        }
        let digest: [u8; 32] = Sha256::digest(&bytes).into();
        if &digest != image.digest().as_bytes() {
            return Err(UserImageError::Mismatch);
        }
        let encoded = STANDARD.encode(&bytes);
        drop(bytes);
        blocks.push(json!({
            "type": "image",
            "mimeType": image.media_type().as_str(),
            "data": encoded,
        }));
    }
    Ok(ImageBlocks {
        blocks,
        charge: None,
    })
}

/// One read, with a panic in the injected source turned into a typed failure
/// instead of unwinding through the caller's task.
async fn read_one(
    source: &dyn UserImageSource,
    image: ImageReference,
) -> Result<Vec<u8>, UserImageError> {
    let Ok(read) = catch_unwind(AssertUnwindSafe(|| source.read(image))) else {
        tracing::error!("user image source panicked while starting a read");
        return Err(UserImageError::Unavailable);
    };
    let mut read = pin!(read);
    poll_fn(
        |context| match catch_unwind(AssertUnwindSafe(|| read.as_mut().poll(context))) {
            Ok(poll) => poll,
            Err(_) => {
                tracing::error!("user image source panicked during a read");
                Poll::Ready(Err(UserImageError::Unavailable))
            }
        },
    )
    .await
}

/// What a `file://` URI built here may be written in: the RFC 3986 unreserved
/// set, the `/` that separates its segments, and the `%` that introduces an
/// escape. The scheme adds `:`.
///
/// This is an allowlist and it is the claim, not a summary of one. Every other
/// byte of a path — every reserved character, every delimiter, every byte of
/// every character outside ASCII — is written as `%XX`, so what may appear in
/// a URI does not depend on what a person may name a file.
pub(super) const URI_ALPHABET: &str =
    "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~/%:";

/// The `file://` URI naming `path`, percent-encoded down to [`URI_ALPHABET`].
///
/// Built here rather than through `Url::from_file_path`, which asks the
/// compiled target what an absolute path looks like: these paths are the
/// agent's, the agent runs on Unix, and this must answer the same on every
/// target the crate compiles for.
///
/// **Why an allowlist and not a list of characters to escape.** The adapter
/// interpolates this into `[@label](uri)`, so the URI sits inside a markdown
/// link's destination. Twice now a rule of the form "escape the characters
/// that matter" has been written here and been wrong about which ones matter:
/// first `)`, which ends a destination at the first unmatched one, and then
/// `\`, which escapes whatever follows it and so can consume the adapter's own
/// closing parenthesis. Both were found after shipping. An allowlist does not
/// require knowing markdown's grammar: the unreserved set contains no markdown
/// metacharacter at all, and nothing outside it survives, so no future reading
/// of the grammar can turn a path into syntax.
///
/// `/` keeps its meaning — it is the segment separator, and the domain has
/// already refused an empty, `.` or `..` segment, which are the only ones that
/// would not survive. Nothing else is left as itself.
fn file_uri(path: &str) -> String {
    let mut uri = String::with_capacity(FILE_URI_SCHEME.len() + path.len());
    uri.push_str(FILE_URI_SCHEME);
    for byte in path.bytes() {
        match byte {
            b'/' | b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                uri.push(char::from(byte));
            }
            other => {
                uri.push('%');
                uri.push(char::from(b"0123456789ABCDEF"[usize::from(other >> 4)]));
                uri.push(char::from(b"0123456789ABCDEF"[usize::from(other & 0x0f)]));
            }
        }
    }
    debug_assert!(
        uri.chars()
            .all(|character| URI_ALPHABET.contains(character)),
        "a URI left its own alphabet: {uri}"
    );
    uri
}

/// `name` as the label of a markdown link: every ASCII punctuation character
/// backslash-escaped, everything else left as itself.
///
/// The label is the other string the adapter interpolates, into `[@label]`, and
/// it is a display name we choose rather than a path we must preserve. So it is
/// constrained here instead of constraining what a person may call a file.
///
/// CommonMark defines exactly one escape: a backslash before an ASCII
/// punctuation character stands for that character, and a backslash anywhere
/// else is a literal backslash. Escaping *all* of ASCII punctuation — the same
/// set, which [`char::is_ascii_punctuation`] is — makes the label contain no
/// unescaped ASCII punctuation at all. Every character in it is then either
/// text that no grammar built out of ASCII can read as syntax, or an escape
/// that stands for one. There is nothing left to enumerate: this does not need
/// to know which characters delimit a label, only that whichever they are, they
/// are ASCII punctuation.
///
/// Escaping only the three that matter today — `\`, `[`, `]` — would render
/// more prettily and would be the third version of the rule that was right
/// about the characters it thought of. A file named `report.pdf` reaches the
/// model as `report\.pdf` in the raw prompt and as `report.pdf` once rendered;
/// that is the price, and it is paid once per attachment.
fn markdown_label(name: &str) -> String {
    let mut label = String::with_capacity(name.len());
    for character in name.chars() {
        if character.is_ascii_punctuation() {
            label.push('\\');
        }
        label.push(character);
    }
    label
}

/// The content blocks for `message`: the earlier turns it is given after a
/// fork, a switch, or a session restart ([`history_text`]), then what apps gave the model,
/// when any did ([`app_model_context_text`]), then the notes it takes, then
/// its text, then its images in attachment
/// order, then a link to each of its files. `images` must be what
/// [`read_images`] answered for this message.
///
/// A file becomes a `resource_link`, which is one of the two block kinds every
/// ACP agent accepts. It carries no content: the agent puts the link in the
/// text the model reads, and the model opens the file with its own file tool or
/// does not. Nothing here waits to find out, and nothing here reads the file.
///
/// # Errors
///
/// [`AgentError::Protocol`] when the block count disagrees with the message,
/// which no caller in this crate can cause; nothing is sent in that case.
pub(crate) fn content_blocks(
    message: &UserMessage,
    images: ImageBlocks,
) -> Result<Vec<Value>, AgentError> {
    if images.blocks.len() != message.images().len() {
        return Err(AgentError::Protocol(
            "resolved image blocks do not match the message".into(),
        ));
    }
    let mut blocks = Vec::with_capacity(9 + images.blocks.len() + message.files().len());
    if let Some(history) = history_text(message) {
        blocks.push(json!({"type":"text","text":history}));
    }
    if let Some(context) = app_model_context_text(message) {
        blocks.push(json!({"type":"text","text":context}));
    }
    if let Some(rules) = project_rules_text(message) {
        blocks.push(json!({"type":"text","text":rules}));
    }
    if let Some(notes) = notes_text(message) {
        blocks.push(json!({"type":"text","text":notes}));
    }
    if let Some(origin) = origin_text(message) {
        blocks.push(json!({"type":"text","text":origin}));
    }
    if let Some(artifact) = artifact_text(message) {
        blocks.push(json!({"type":"text","text":artifact}));
    }
    if let Some(press) = press_text(message) {
        blocks.push(json!({"type":"text","text":press}));
    }
    if let Some(words) = person_words_text(message) {
        blocks.push(json!({"type":"text","text":words}));
    }
    if let Some(text) = message.text() {
        blocks.push(json!({"type":"text","text":text.as_str()}));
    }
    blocks.extend(images.blocks);
    for file in message.files() {
        blocks.push(json!({
            "type": "resource_link",
            "uri": file_uri(file.path()),
            "name": markdown_label(file.name()),
        }));
    }
    Ok(blocks)
}

#[cfg(test)]
#[path = "../../tests/acp/executions/prompt_content.rs"]
mod tests;

#[cfg(all(test, unix))]
#[path = "../../tests/acp/executions/prompt_link_attacks.rs"]
mod link_attack_tests;
