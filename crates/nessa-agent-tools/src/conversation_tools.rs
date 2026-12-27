//! Source-bound agent conversation tools over the gateway's existing MCP relay.
use nessa_conversation::application::{
    answer_pages, derived_id, error_code, event_error_code, project_events, validate_event_cursor,
    AgentToolRequest, AgentToolSource, ConversationCaller, ConversationError,
    ConversationEventError, ConversationService, EventProgress, PaneConversation, PlaceRefused,
    ReportRegistration, RequestedAgent, RequestedConversation, SourcePermits, SubmissionMode,
    SubmissionSettled, SubmittedCommand, SubmittedMessage, SubmittedPersonWords, ThreadEvent,
    ThreadReport, ThreadStart, ThreadTurn, WindowControlError, WindowControlVia, WindowReading,
    WindowTarget, CREATE_STEP, MAX_EVENT_READERS, PLACE_REFUSED,
};
use nessa_chat_artifacts::{ChatArtifacts, PublishOver};
use nessa_conversation::application::{
    format_stale_rule_basis, AccessRequestOutcome, ChainEnd, DecisionScreenInput,
    DecisionScreenOutcome, DirectoryToolAnswer, DirectoryToolRequest, HelperNotesEditInput,
    HelperProposeRuleInput, TurnChain, TurnOrigin, TurnReading, ACCESS_ABOVE_CALLER,
    ASK_OWNER_TOOL, DECISION_SCREEN_TOOL, HELPER_LIST_PROJECT_ARTIFACTS_TOOL,
    HELPER_NOTES_EDIT_TOOL, HELPER_PROPOSE_RULE_TOOL, HELPER_READ_CHAT_TOOL,
    HELPER_READ_PROJECT_ARTIFACT_TOOL, HELPER_READ_PROJECT_CONTEXT_TOOL, MAX_CHAT_READ_TURNS,
    MAX_DIRECTORY_WRITE_BYTES, MAX_EARLIER_TURNS, MAX_TURN_HOPS, MOST_TURNS_WITHOUT_PERSON,
    OWN_WORDS_ONLY, PROJECT_RULES_TOOL, PUBLISH_FILE_TOOL, PUBLISH_PAGE_TOOL, READ_TURN_TOOL,
    REQUEST_ACCESS_TOOL, WAITS_FOR_PERSON,
};
use crate::decision_helper_tools;
use crate::helper_answers;
pub use crate::owner_ask::{owner_ask, owner_ask_input_schema};
use crate::owner_ask::{parse, supplied, Ask};
use nessa_agent_domain::agent_execution::{prompts::UserMessage, sessions::SessionId};
use nessa_conversation::timer::clock;
use nessa_mcp_servers::application::{BuiltInAnswer, BuiltInFuture, BuiltInServer};
use nessa_agent_domain::model_metadata::value_objects::EffortLevel;
use nessa_agent_ports::agent_execution::{
    commands::{
        CreationFailure, CreationStage, CreationStorage, MutationFailure, MutationOutcome,
        MutationReceipt, MutationStage,
    },
    sessions::{
        ArtifactId, CommittedEventCursor, EventRead, EventReadError, EventReadLimits, EventStart,
        NoteState,
    },
};
use nessa_conversation_core::decision_helper::{
    MAX_HELPER_NOTE_BYTES, MAX_HELPER_NOTE_SOURCE_BYTES, MAX_SCREENING_REASON_BYTES,
    MAX_WHY_YOU_BYTES,
};
use nessa_conversation_core::project_rules::{MAX_RULE_SOURCE_LABEL_BYTES, MAX_RULE_TEXT_BYTES};
use nessa_conversation_core::ConversationId;
use nessa_session_view::domain::ConversationApprovalMode;
use nessa_session_view::view::{
    RaisedAccess, MAX_ASK_ASSUMPTIONS, MAX_ASK_CHOICES, MAX_ASK_DETAILS, MAX_ASK_JSON_BYTES,
    MAX_ASK_LINE_BYTES, MAX_ASK_QUESTION_WORDS, MIN_ASK_CHOICES, RETURN_PREFIX,
};
use nessa_timer::clock::Instant;
use nessa_types::agents::AgentId;
use nessa_types::agents::ListedAgents;
use nessa_workspace_windows::{
    OpenPlace, PaneContent, WidgetRef, WindowAction, WindowPanel, WindowShowing, WindowSide,
    WindowView,
};
use serde::{Deserialize, Deserializer};
use serde_json::{json, Value};
use std::{
    future::Future,
    sync::{Arc, OnceLock},
    time::Duration,
};
use tokio::sync::watch;

pub(super) const SERVER_NAME: &str = "nessa-agents";
const MAX_WAIT_MS: u64 = 30_000;
const DEFAULT_LIMIT: usize = 50;
const MAX_LIMIT: usize = 100;
const SUBSCRIPTION_SETUP_TIMEOUT: Duration = Duration::from_secs(10);
/// The wait before retrying a read step every physical read worker refused.
const READ_RETRY: Duration = Duration::from_millis(25);
/// The most of a thread's reply one subscribe answer carries, within the
/// answer's own 32 KiB with room for its events.
const MAX_REPLY_BYTES: usize = 16 * 1024;
const REPLY_CUT: &str = "\n[cut to fit]";

pub struct ConversationTools {
    service: OnceLock<ConversationService>,
    artifacts: OnceLock<Arc<ChatArtifacts>>,
    transcript_tools: Vec<Value>,
    readers: Arc<SourcePermits>,
    agents: Arc<dyn ListedAgents>,
}
impl ConversationTools {
    pub fn new(agents: Arc<dyn ListedAgents>) -> Arc<Self> {
        Arc::new(Self {
            service: OnceLock::new(),
            artifacts: OnceLock::new(),
            transcript_tools: super::transcript_tools::definitions(),
            readers: Arc::new(SourcePermits::new(MAX_EVENT_READERS)),
            agents,
        })
    }
    pub fn attach(&self, service: ConversationService) {
        let _ = self.service.set(service);
    }
    pub fn attach_artifacts(&self, artifacts: Arc<ChatArtifacts>) {
        let _ = self.artifacts.set(artifacts);
    }
}
impl BuiltInServer for ConversationTools {
    fn name(&self) -> &str {
        SERVER_NAME
    }
    fn configuration(&self) -> Vec<String> {
        vec!["conversation-tools/1".into()]
    }
    fn skills(&self) -> Option<&nessa_agent_domain::mcp_skills::SkillCatalog> {
        static SKILLS: OnceLock<nessa_agent_domain::mcp_skills::SkillCatalog> = OnceLock::new();
        Some(SKILLS.get_or_init(|| {
            use nessa_agent_domain::mcp_skills::{SkillCatalog, SkillDefinition, SkillFile};
            SkillCatalog::new(vec![SkillDefinition {
                skill_path: "nessa-agents".to_owned(),
                files: vec![
                    SkillFile::markdown(
                        "SKILL.md",
                        "---\n\
name: nessa-agents\n\
description: Orchestrate child threads, manage desktop panes and windows, and request owner input or access in Nessa.\n\
---\n\n\
# Driving Nessa agents and windows\n\n\
Use this server to coordinate multi-thread work and desktop layout.\n\n\
## Core workflow\n\n\
1. Create a thread with `create_thread` and its first message, the work you hand it, in one call (pass `requestId` for an idempotent retry, and `access` to start it below or at your own access, and `where` to run it on another machine: see `references/workflows.md`).\n\
2. Wait for its reply with `subscribe` and the returned `executionId`, or end your turn and its report wakes you; send it more work with `send_message`.\n\
3. Inspect completed turns with `read_turn` and stop runaway work with `stop_thread` or `close_thread`.\n\
4. Read `references/workflows.md` for window/pane arrangement and owner approval patterns.\n",
                    ),
                    SkillFile::markdown(
                        "references/workflows.md",
                        "# Nessa agent & window workflows\n\n\
## Window and pane layout\n\
- Call `read_window` before `arrange_window` so pane references match the live layout.\n\
- Use `open_thread`, `focus_pane`, `close_pane`, and `show_panel_tab` to surface active threads to the person.\n\n\
## Owner interaction\n\
- Use `ask_owner` for structured decisions that require human input, instead of your own question tool: add `background` and `steps` when the person needs context to decide. When you need a location, give one choice `picks: \"folder\"` so they pick it in a folder window.\n\
- Use `request_access` when a turn needs elevated workspace or tool access.\n\n\
## Explaining a change\n\
- Call `read_changes` for what changed in this conversation's repository and its version, then `set_change_guide` with that version to write the guide a reviewer reads. On `revision_moved`, read the changes again.\n\n\
## Keeping your plan\n\
- Call `update_plan` with every step and its status (pending, in_progress, done, failed, skipped) when work takes more than a couple of steps, and again whenever a step starts, finishes, fails or is dropped. It shows above the chat's composer. Keep dropped steps as skipped with a note, and use it instead of your own todo tool.\n\n\
## Showing the person your work\n\
- In a chat that shows only what its agent posts, `post_message` is what the person reads; anywhere else just reply.\n\
- Use `whoami` to inspect your current chat, model and subagents. Read earlier messages with `read_transcript`, search words and tool activity with `search_transcript`, and fetch a referenced upload with `read_attachment`. Follow next or nextOffset until absent. Forks carry earlier text only.\n\
- Call `publish_file` with a file's path to show the person a file you made; its description says which files. It appears in the chat as a card and in Outputs. Change a markdown or HTML document with `edit_artifact` and its artifactId, never by publishing a new file over it: that is refused unless you mean to replace all of it. Read one with `read_artifact`; `list_artifacts` finds the chat's artifacts in a later turn. When the person asks about an artifact, the message names it, its version and any passage they selected or comment they asked from: read it, change it with `edit_artifact`, and answer a comment with `reply_to_artifact_comment` (`list_artifact_comments` shows the threads); pass the thread's commentId to `edit_artifact` for a change made for it.\n\n\
- When the person asks to publish or share an HTML page or a markdown document on the web, or to update its published page, call `publish_page` with its artifactId. They see a card and answer it; never say it is published before the tool answers, and give them the url it answers.\n\n\
## A folder shared with you\n\
- In a turn started by someone a computer's owner shared one folder with, only `directory_list`, `directory_read` and `directory_write` work, and only inside that folder. Each write asks the folder's owner first.\n\n\
## A thread on another machine\n\
- Pass `where: \"new\"` with `access` auto or full when work is heavy, long or should not touch this computer. Its files go there and come back with every turn, to the branch and folder the answer names under `where`. The project's `.env` and other secret files go along if the project's own ignore rules name them; what changes in them there comes into the thread's folder, not into the project.\n\
- Commit or review its work in that folder, then merge the branch. Close the thread when it is done: that deletes its machine. The number of such machines is limited; past it the answer is `place_refused`.\n\n\
## Concurrency limits\n\
- A turn a report starts may read the report and call only `whoami`, `read_turn`, `read_transcript`, `search_transcript`, `read_attachment`, `ask_owner`, `read_changes`, `set_change_guide`, `publish_file`, `list_artifacts`, `read_artifact`, `edit_artifact`, `list_artifact_comments`, `reply_to_artifact_comment`, `update_plan` and `post_message`; it cannot start threads or `subscribe`. In the chat that leads a project it can also `send_message` to the project's other threads, as its own words and without `attach`. Hand out work and wait for it in a turn the person started.\n- Threads at work and threads made but not yet given work both count toward the limit. If `create_thread` returns `thread_limit_reached`, stay in this turn: close a thread, or call `subscribe` with a busy thread's threadId and executionId until its turn ends, then create the next one. A place can free a moment after the turn ends, so if it is refused again, try `create_thread` again.\n",
                    ),
                ],
            }])
            .expect("built-in nessa-agents skill catalog is valid")
        }))
    }
    fn tools(&self) -> Vec<Value> {
        let listed: Vec<String> = self
            .agents
            .listed()
            .ids()
            .map(|agent| agent.name().to_owned())
            .collect();
        let identity = json!({
            "type": "string",
            "description": "Optional stable request identity for intentional retries. Reuse it with the same arguments to recover the original receipt.",
        });
        let attach = json!({
            "type": "array",
            "items": {"type": "string", "minLength": 1, "maxLength": 256},
            "minItems": 1,
            "maxItems": UserMessage::MAX_PERSON_WORDS,
            "description": "Messages the person wrote in this conversation, to pass on in their exact words: \"current\" for the one that started this turn, or a turnId from read_transcript. Nessa copies the text itself and gives it to the other agent beside your message, marked as the person's own; you cannot change it. Text only: say in your message what their files or images show. A thread on another machine takes none. Use it whenever you hand on what they asked.",
        });
        vec![
            json!({
                "name": "create_thread",
                "description": format!("Create a thread owned by the person whose turn is calling and send it its first message from you, in one call (a message the person types into the new thread first runs before it). Returns its threadId and the executionId of your message's turn; when the turn ends, its report wakes you as a new turn, as send_message's does, or wait for it with subscribe and the executionId. Uses the configured default agent/model unless you name them. It starts in Ask, or in a channel you made at your conversation's approval mode, unless you pass access (ask, auto or full): never above the access this conversation runs at (higher answers access_above_caller and makes nothing; ask the person with request_access first). In a channel you made it stays in your conversation's channel. It works in the project's folder on this computer unless you pass where: new gives it a machine of its own in the person's cloud, and the id of a cloud box they have uses that one. Its project files, uncommitted ones too, then go there before each turn and come back after it, into a branch and folder of its own on this computer, which the answer names under where; merge that branch's work yourself. Such a machine costs the person money while it runs: it stops when the thread is idle and is deleted when the thread is closed, so close_thread each one that is done. It needs access auto or full, since nobody can answer a review there, and a project folder that is a git repository; otherwise the answer is place_refused with the reason and nothing is made. Pass requestId to retry safely within this turn: the same requestId and arguments never make a second thread or send the message twice. If the thread is made but its first message is not confirmed, the answer is first_message_not_sent with the threadId and requestId: call again in this turn with the same requestId, message and attach. From a later turn a used requestId makes nothing and answers request_conflict naming the thread and whether its first message is on record: then send_message it or close_thread it. When the configuration bounds how many threads one conversation may have at work, threads at work and threads made but not yet given work both count, and past it this answers thread_limit_reached: inside this turn, close a thread, or wait for a busy thread with subscribe and its executionId, then create the next. Only a turn the person started may create threads; a turn a report starts cannot.{LINK_USE}"),
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "message": {"type": "string", "description": "The thread's first message: the work you hand it, in plain text."},
                        "attach": attach,
                        "requestId": identity,
                        "agent": {"type": "string", "enum": listed},
                        "model": {"type": "string"},
                        "effort": {"type": "string", "description": "The thinking level it works at, one its model lists, such as medium or high. Left out, the agent uses its own. A level the model does not list answers invalid_request and makes nothing."},
                        "access": {"type": "string", "enum": ["ask", "auto", "full"], "description": "The access the thread starts at, at most this conversation's own."},
                        "where": {"type": "string", "description": "Where its turns run: here (default), new for a cloud machine of its own, or the id of a cloud box the person has. An unknown id is refused with the ones there are."},
                    },
                    "required": ["message"],
                    "additionalProperties": false,
                },
                "annotations": {"readOnlyHint": false, "destructiveHint": false, "openWorldHint": false},
            }),
            json!({
                "name": "send_message",
                "description": format!("Send plain text in another thread of the same owner. queued (default) starts a queued turn; steering uses the existing steering semantics; passive records a note without starting or steering a turn. When a queued or steering message's turn ends, a report with the thread's outcome and final reply is queued into this conversation as a new turn (reportsBack: true), so there is no need to poll for it: end your turn and the report wakes you. To use the reply in this turn, call subscribe once with this threadId and the returned executionId; the report is then not sent, unless the reply came back cut (replyCut: true) or the report was already queued before that call. A turn a report starts, or a project notice, cannot create threads or subscribe. It can send messages only if this chat leads its project: to the project's other threads, without attach, and they reach that thread as your words, never as the person's or their approval. After 10 such turns in a row without the person it answers waits_for_person: post, or use ask_owner, and end your turn. Retry with identical thread, text and mode using the same requestId. Passive notes and active submissions retain separate existing operation namespaces.{LINK_USE}"),
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "threadId": {"type": "string"},
                        "message": {"type": "string"},
                        "attach": attach,
                        "mode": {"type": "string", "enum": ["queued", "steering", "passive"], "default": "queued"},
                        "requestId": identity,
                    },
                    "required": ["threadId", "message"],
                    "additionalProperties": false,
                },
                "annotations": {"readOnlyHint": false, "destructiveHint": false, "openWorldHint": false},
            }),
            json!({
                "name": "subscribe",
                "description": "Wait for a thread's turn, or read its events. To get the reply to a message you sent, pass the executionId send_message returned: the call waits (up to waitMs, default and most 30000) and returns turn: {finished: true, outcome, reply} as soon as that turn ends, even if it already had. turn.replyCut: true means the reply was cut to fit, and the turn's report still comes with the whole reply. If turn.finished is false it is still running: call again the same way, or end your turn and its report wakes you; a turn a report starts cannot call subscribe. While waiting it reads past the thread's other events; its cursor continues after everything it read. Without executionId it returns the next committed events (metadata only; an empty answer means nothing new yet when more is false, or, with timedOut: true and more: true, that the read ran out of time before reaching an event: call again with its cursor) and a cursor; repeat with after to continue, omit after to start from now, or use replay:true to start from the beginning. A turn.ended event comes with turn: {outcome, reply}: the turn's settled end, the same its report carries, which can differ from the event's own local outcome when settlement later replaced it (its settlement events follow after the cursor). This call does not send a message, run an agent, or arrange a future model turn.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "threadId": {"type": "string"},
                        "executionId": {"type": "string", "description": "Wait for this turn's end and return its reply. Mutually exclusive with replay."},
                        "after": {"type": "string"},
                        "replay": {"type": "boolean", "description": "Replay retained events from the beginning. Mutually exclusive with after. Use after send_message when no prior checkpoint exists."},
                        "waitMs": {"type": "integer", "minimum": 0, "maximum": MAX_WAIT_MS},
                        "limit": {"type": "integer", "minimum": 1, "maximum": MAX_LIMIT},
                    },
                    "required": ["threadId"],
                    "additionalProperties": false,
                },
                "annotations": {"readOnlyHint": true, "openWorldHint": false},
            }),
            json!({
                "name": "stop_thread",
                "description": "Stop one execution in a thread of the same owner. Defaults to the current active execution captured when called. A queued execution is withdrawn; an active execution is cancelled; a finished execution is already final. Does not delete or close the thread. Preserve executionId when retrying.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "threadId": {"type": "string"},
                        "executionId": {"type": "string"},
                        "requestId": identity,
                    },
                    "required": ["threadId"],
                    "additionalProperties": false,
                },
                "annotations": {"readOnlyHint": false, "destructiveHint": true, "openWorldHint": false},
            }),
            json!({
                "name": "read_window",
                "description": "Read what the person's Nessa desktop windows show right now, as the window last said: whether the sidebar, session list and right panel are open, what fills the content region, and every pane left to right and top to bottom with its position in words (\"left\", \"right\", \"top left\"...), its share of the width and height, whether it is focused, and what it shows. The right panel is the focused chat's: panel.open is \"open\" or \"closed\", panel.tabs lists each widget tab (plugin and id) in the order opened, and panel.front is the tab in front when there is one. A widget there is on screen only while the panel is open. A conversation pane gives its threadId with its title, agent and model, so \"the session on the right\" can be found and used with send_message or subscribe. An app pane gives the app and which of its views it shows, never what the page says. The pane showing this conversation is marked you: true, and `you` says where this conversation is shown, if anywhere. No windows means no desktop window is open and publishing now.",
                "inputSchema": {
                    "type": "object",
                    "properties": {},
                    "additionalProperties": false,
                },
                "annotations": {"readOnlyHint": true, "openWorldHint": false},
            }),
            json!({
                "name": "arrange_window",
                "description": "Change what the person's Nessa desktop window shows, as they would with a click: open or close the sidebar, the session list or the focused chat's right panel (\"open\" or \"closed\", the words read_window uses), or show the panes or the Agents overview (view). Give one or more fields; each is done in the order listed here, and a failure stops the rest. It acts on the window showing this conversation, else the most recent one. Nothing is lost: each change is undone the same way. Answers what each field changed, and the window as read_window reads it after.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "sidebar": {"type": "string", "enum": ["open", "closed"]},
                        "sessionList": {"type": "string", "enum": ["open", "closed"], "description": "The session list beside the sidebar. A window in the sidebar arrangement has none."},
                        "panel": {"type": "string", "enum": ["open", "closed"], "description": "The focused chat's right panel."},
                        "view": {"type": "string", "enum": ["panes", "agents"], "description": "What fills the content region: the panes, or the Agents overview over them."},
                    },
                    "additionalProperties": false,
                },
                "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
            }),
            json!({
                "name": "show_panel_tab",
                "description": "Bring one of the focused chat's right-panel tabs to the front and open the panel, in the person's Nessa desktop window. Name the tab by the plugin and id read_window lists under panel.tabs. Answers the window as read_window reads it after.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "plugin": {"type": "string"},
                        "id": {"type": "string"},
                    },
                    "required": ["plugin", "id"],
                    "additionalProperties": false,
                },
                "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
            }),
            json!({
                "name": "open_thread",
                "description": "Show a thread (any conversation of the person's, by its threadId) in the person's Nessa desktop window and focus it. where: \"beside\" (default) splits the focused pane, to the right if the room allows, else below, and where neither fits shows it in the focused pane; \"right\" or \"below\" splits that way only; \"here\" shows it in the focused pane in place of what it shows. A thread already on screen is focused where it is. Answers the window as read_window reads it after.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "threadId": {"type": "string"},
                        "where": {"type": "string", "enum": ["beside", "right", "below", "here"], "default": "beside"},
                    },
                    "required": ["threadId"],
                    "additionalProperties": false,
                },
                "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
            }),
            json!({
                "name": "focus_pane",
                "description": "Focus the pane showing this thread in the person's Nessa desktop window, so what they type goes there. The thread must be on screen (read_window lists it). Answers the window as read_window reads it after.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "threadId": {"type": "string"},
                    },
                    "required": ["threadId"],
                    "additionalProperties": false,
                },
                "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
            }),
            json!({
                "name": "close_pane",
                "description": "Close the pane showing this thread in the person's Nessa desktop window, as ⌘W does. The thread itself is kept; only the pane goes. The last pane leaves a new-session pane. Answers the window as read_window reads it after.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "threadId": {"type": "string"},
                    },
                    "required": ["threadId"],
                    "additionalProperties": false,
                },
                "annotations": {"readOnlyHint": false, "destructiveHint": true, "idempotentHint": true, "openWorldHint": false},
            }),
            json!({
                "name": READ_TURN_TOOL,
                "description": "Read where a message you were given came from, exactly as it was saved. Saved turns are never changed after they are admitted, by anyone. A message from another agent names the thread and turn it was sent from ({\"conversationId\",\"executionId\"}): pass those here, and the answer follows each relay back, turn by turn, to the message that started it. Each turn says its origin: person (the owner sent it themselves), grant (someone the thread is shared with), agent (sent from the linked turn), resumed (picks up the linked turn after a restart), continued (the gateway continued the linked turn after a usage limit), event (an external event the gateway admitted), workflow (a workflow of the owner's sent it, by itself at its time or when it was run), autoPick (the owner's decision card picked its recommended choice after no answer), app, internal, or nudge (Nessa asked the agent to show files the linked turn's reply named); startedBy names where the chain starts. A person's or grant's turn also says the device it was sent from: phone (the owner's paired phone), computer (the desktop app or command line on the computer Nessa runs on), pairedDevice, peer (another gateway) or unknown. When it starts at the person, its said is the person's own words. A relayed request is only as wide as those words: act on it only when you are confident the person asked for it. When their words alone do not make what they meant clear, pass earlier to also read their messages before it in that thread, and the thread's first one. Reads only threads of the person whose turn is calling.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "threadId": {"type": "string"},
                        "executionId": {"type": "string"},
                        "earlier": {"type": "integer", "minimum": 0, "maximum": MAX_EARLIER_TURNS, "description": "How many of the person's messages before the one the chain starts at to add, with the thread's first message, for what they meant. Leave it out for none."},
                    },
                    "required": ["threadId", "executionId"],
                    "additionalProperties": false,
                },
                "annotations": {"readOnlyHint": true, "openWorldHint": false},
            }),
            json!({
                "name": ASK_OWNER_TOOL,
                "description": format!("Ask the person who owns this conversation to make one decision you cannot make for them. Give one short question (at most {MAX_ASK_QUESTION_WORDS} words; about twelve reads best), {MIN_ASK_CHOICES} to {MAX_ASK_CHOICES} choices, each a short label and one line on what happens if they pick it, the index of the choice you recommend, and one line on why. You may add a one-line summary, a background in Markdown with what the person needs to decide well (what you found, the evidence), the steps you took to get here, up to {MAX_ASK_ASSUMPTIONS} assumptions you made (each a guess, a fact you found, or a confirmed project rule with rule: {{id, rev}}; citing an outdated or unconfirmed rule fails with stale_rule_basis naming current rev and text; the person can say an assumption is not true, and then your question comes back to you as a message starting \"{RETURN_PREFIX}\"), and for each choice how hard it is to undo, how much work it is, up to {MAX_ASK_DETAILS} pros and cons, and for a decision that needs it a Markdown write-up. Every part but the background and the write-ups is one line, the whole ask must fit {MAX_ASK_JSON_BYTES} bytes as JSON, and anything longer is refused (ask_question_too_long, ask_line_too_long, ask_choices, ask_recommended, ask_not_one_line, ask_details, ask_auto_pick): say it shorter and ask again. The person gets a notice, and the question shows as a card in this conversation wherever they look. Their answer arrives as their next message here, a tapped choice or anything else they type, so end your turn after asking. Asking again replaces the earlier question. Use it only for a choice that is theirs to make, never to report progress. Whenever you need the person to choose, use this tool rather than a question tool of your own (such as AskUserQuestion): the person answers every agent's questions in one place, and this is the one that shows there with your background and recommendation."),
                "inputSchema": owner_ask_input_schema(),
                "annotations": {"readOnlyHint": false, "destructiveHint": false, "openWorldHint": false},
            }),
            json!({
                "name": PROJECT_RULES_TOOL,
                "description": "Read the confirmed project rules and their current revisions for this conversation's project. Follow these rules without asking, and cite exact {id, rev} when an ask_owner assumption rests on one.",
                "inputSchema": {
                    "type": "object",
                    "properties": {},
                    "additionalProperties": false,
                },
                "annotations": {"readOnlyHint": true, "openWorldHint": false},
            }),
            json!({
                "name": DECISION_SCREEN_TOOL,
                "description": "Record a single screening verdict (surface, return or answer) and private prediction for an open ask in this project. Available only to the person's decision helper.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "askId": {"type": "string", "minLength": 32, "maxLength": 32},
                        "verdict": {"type": "string", "enum": ["surface", "return", "answer"]},
                        "stakes": {"type": "string", "enum": ["low", "medium", "high"]},
                        "whyYou": {"type": "string", "minLength": 1, "maxLength": MAX_WHY_YOU_BYTES},
                        "returnReason": {"type": "string", "minLength": 1, "maxLength": MAX_SCREENING_REASON_BYTES},
                        "choice": {"type": "integer", "minimum": 0, "maximum": MAX_ASK_CHOICES - 1, "description": "With verdict answer: the index of the easy-to-undo choice to answer with."},
                        "answerReason": {"type": "string", "minLength": 1, "maxLength": MAX_SCREENING_REASON_BYTES, "description": "With verdict answer: one line on why, shown to the person."},
                        "prediction": {
                            "type": "object",
                            "properties": {
                                "option": {"type": "integer", "minimum": 0, "maximum": MAX_ASK_CHOICES - 1},
                                "confidence": {"type": "number", "minimum": 0, "maximum": 1},
                            },
                            "required": ["option"],
                            "additionalProperties": false,
                        },
                        "note": {"type": "string", "minLength": 1, "maxLength": MAX_SCREENING_REASON_BYTES},
                    },
                    "required": ["askId", "verdict"],
                    "additionalProperties": false,
                },
                "annotations": {"readOnlyHint": false, "destructiveHint": false, "openWorldHint": false},
            }),
            json!({
                "name": HELPER_READ_PROJECT_CONTEXT_TOOL,
                "description": "Read-only snapshot of project instructions, memory files, confirmed rules, project chat, other threads' summaries, and your notes. Available only to the decision helper.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "askingConversationId": {"type": "string", "minLength": 36, "maxLength": 36},
                    },
                    "additionalProperties": false,
                },
                "annotations": {"readOnlyHint": true, "openWorldHint": false},
            }),
            json!({
                "name": HELPER_READ_CHAT_TOOL,
                "description": "Read-only bounded transcript of a conversation in this project (such as the asking chat or project chat). Available only to the decision helper.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "conversationId": {"type": "string", "minLength": 36, "maxLength": 36},
                        "limit": {"type": "integer", "minimum": 1, "maximum": MAX_CHAT_READ_TURNS},
                    },
                    "required": ["conversationId"],
                    "additionalProperties": false,
                },
                "annotations": {"readOnlyHint": true, "openWorldHint": false},
            }),
            json!({
                "name": HELPER_LIST_PROJECT_ARTIFACTS_TOOL,
                "description": "Read-only list of published artifacts across this project or one conversation in it. Available only to the decision helper.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "conversationId": {"type": "string", "minLength": 36, "maxLength": 36},
                    },
                    "additionalProperties": false,
                },
                "annotations": {"readOnlyHint": true, "openWorldHint": false},
            }),
            json!({
                "name": HELPER_READ_PROJECT_ARTIFACT_TOOL,
                "description": "Read-only bounded text content of a published artifact in this project. Available only to the decision helper.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "conversationId": {"type": "string", "minLength": 36, "maxLength": 36},
                        "artifactId": {"type": "string", "minLength": 32, "maxLength": 32},
                        "version": {"type": "integer", "minimum": 1},
                    },
                    "required": ["conversationId", "artifactId"],
                    "additionalProperties": false,
                },
                "annotations": {"readOnlyHint": true, "openWorldHint": false},
            }),
            json!({
                "name": HELPER_NOTES_EDIT_TOOL,
                "description": "List, upsert, or delete your own private decision helper notes for this person and project.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "action": {"type": "string", "enum": ["list", "upsert", "delete"]},
                        "noteId": {"type": "string", "minLength": 1, "maxLength": 64},
                        "text": {"type": "string", "minLength": 1, "maxLength": MAX_HELPER_NOTE_BYTES},
                        "source": {"type": "string", "minLength": 1, "maxLength": MAX_HELPER_NOTE_SOURCE_BYTES},
                        "topic": {"type": "string", "minLength": 1, "maxLength": 160},
                        "sourceAskId": {"type": "string", "minLength": 32, "maxLength": 32},
                    },
                    "required": ["action"],
                    "additionalProperties": false,
                },
                "annotations": {"readOnlyHint": false, "destructiveHint": false, "openWorldHint": false},
            }),
            json!({
                "name": HELPER_PROPOSE_RULE_TOOL,
                "description": "Propose a new or updated project rule for a person to review and confirm. Available only to the decision helper.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "text": {"type": "string", "minLength": 1, "maxLength": MAX_RULE_TEXT_BYTES},
                        "ruleId": {"type": "string", "minLength": 1, "maxLength": 64},
                        "baseRev": {"type": "integer", "minimum": 1},
                        "askId": {"type": "string", "minLength": 32, "maxLength": 32},
                        "label": {"type": "string", "minLength": 1, "maxLength": MAX_RULE_SOURCE_LABEL_BYTES},
                    },
                    "required": ["text"],
                    "additionalProperties": false,
                },
                "annotations": {"readOnlyHint": false, "destructiveHint": false, "openWorldHint": false},
            }),
            json!({
                "name": REQUEST_ACCESS_TOOL,
                "description": "Ask the person who owns this conversation to raise its access, when your work needs more than the access it has: auto (run most commands without asking them) or full (run any command, never asking). Give the access and one line on why you need it. The person sees a red card with Nessa's own question, Approve and Not now; you cannot word it. Approve raises the access by the person's own hand, then sends \"Approve\" as their next message here; \"Not now\" leaves it as it is. The word is their answer, not your access: the person may type it, so read your access from whether your next commands still ask, and ask again only if the work still needs it. End your turn after asking: the answer comes as the person's next message. Only a turn the person started may ask; a chat already at that access or more is not asked (access_held). Ask only for what the work needs, never ahead of time.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "access": {"type": "string", "enum": ["auto", "full"]},
                        "reason": {"type": "string", "minLength": 1, "maxLength": MAX_ASK_LINE_BYTES, "description": "Why the work needs it, in one line."},
                    },
                    "required": ["access", "reason"],
                    "additionalProperties": false,
                },
                "annotations": {"readOnlyHint": false, "destructiveHint": false, "openWorldHint": false},
            }),
            json!({
                "name": PUBLISH_FILE_TOOL,
                "description": "Show the person a file you made, in this conversation's Outputs, where they can open it. Use it for a deliverable they should see (a report, a plan, a page, an image, an export), not for every file you touch. Give its path, relative to this conversation's folder or absolute inside it; a path or link that leads outside the folder is refused (outside_folder). A regular file of 1 byte to 64 MiB (too_large, empty, not_a_file, not_found). It is shown under its file name, or under name if you give one. Its type comes from the file's own extension, never from name: write a document as .md, a page as .html and a Nessa dashboard as .dashboard.json so it opens as one; a file with no known extension is shown as a download. Publishing the same name again makes its next version, which Outputs shows. A markdown or HTML document is changed with edit_artifact; publishing over one replaces all of it and needs artifactId, baseVersion (its newest version) and replace: true (replace_required, stale_version), and is recorded as a replacement. Answers artifactId, version, the name, digest, size and media type.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "minLength": 1, "maxLength": 4096, "description": "The file, relative to this conversation's folder or absolute inside it."},
                        "name": {"type": "string", "minLength": 1, "maxLength": 255, "description": "What Outputs calls it. Defaults to the file name."},
                        "artifactId": {"type": "string", "minLength": 32, "maxLength": 32, "pattern": "^[0-9a-f]{32}$", "description": "The artifact this publish is a new version of, as an earlier publish answered it."},
                        "baseVersion": {"type": "integer", "minimum": 1, "maximum": nessa_artifacts::domain::MAX_VERSIONS, "description": "The artifact's newest version, which this replaces. Required with artifactId."},
                        "replace": {"type": "boolean", "description": "Replace all of a markdown or HTML document. Only when you mean to discard what is there."},
                    },
                    "required": ["path"],
                    "additionalProperties": false,
                },
                "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
            }),
            json!({
                "name": "directory_list",
                "description": "List a folder inside the one folder its owner shared with the person who started this turn. Only such a turn can use it (no_folder_grant). path is relative to the shared folder; leave it empty for the folder itself. A path or link that leads outside is refused (outside_folder). Answers each entry's name and whether it is a folder or a file, by name, at most 1000 in all. When the answer has after, call again with it for the next entries.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "maxLength": 4096, "description": "Relative to the shared folder."},
                        "after": {"type": "string", "maxLength": 4096, "description": "The after of the previous answer: list the entries named after it."},
                    },
                    "additionalProperties": false,
                },
                "annotations": {"readOnlyHint": true, "destructiveHint": false, "openWorldHint": false},
            }),
            json!({
                "name": "directory_read",
                "description": "Read a UTF-8 text file inside the folder shared with the person who started this turn (no_folder_grant otherwise). path is relative to the shared folder. Answers as much of the file from offset as one answer holds, the file's size in bytes, and next when more is left: call again with offset next for the rest. Refused: outside_folder, not_found, not_a_file, too_large (over 1 MiB), not_text, bad_offset (past the end or inside a character).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "minLength": 1, "maxLength": 4096, "description": "Relative to the shared folder."},
                        "offset": {"type": "integer", "minimum": 0, "description": "The byte to start at: 0, or the next of the previous answer."},
                    },
                    "required": ["path"],
                    "additionalProperties": false,
                },
                "annotations": {"readOnlyHint": true, "destructiveHint": false, "openWorldHint": false},
            }),
            json!({
                "name": "directory_write",
                "description": "Create or replace a file inside the folder shared with the person who started this turn (no_folder_grant otherwise). The folder's owner is asked first and must allow it; if they do not, it is refused. The file's folder must already exist (not_found). Refused: outside_folder, not_a_file, and a grant that does not allow writing.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "minLength": 1, "maxLength": 4096, "description": "Relative to the shared folder."},
                        "content": {"type": "string", "maxLength": MAX_DIRECTORY_WRITE_BYTES, "description": "The whole file, as UTF-8 text, at most this many bytes (too_large otherwise)."},
                    },
                    "required": ["path", "content"],
                    "additionalProperties": false,
                },
                "annotations": {"readOnlyHint": false, "destructiveHint": true, "idempotentHint": true, "openWorldHint": false},
            }),
            json!({
                "name": "close_thread",
                "description": "Close a thread once its work is done and nothing it started needs to keep running. Without threadId it closes this thread: when this turn ends, its agent stops. With threadId it closes a thread this thread created with create_thread (any other is refused with not_your_thread): idle, it stops now; at work, it stops once its turn ends. A thread in the cloud also stops its VM, keeping its files. The thread stays: the person's next message to it opens it again where it left off. Do not call it while a background command should keep running.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "threadId": {"type": "string", "description": "A thread this thread created. Leave it out to close this thread."},
                    },
                    "additionalProperties": false,
                },
                "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
            }),
        ]
        .into_iter()
        .chain([
            super::plan_tool::definition(),
            super::post_tool::definition(),
            super::linked_folder_tool::definition(),
            super::project_tools::definition(),
        ])
        .chain(super::change_tools::definitions())
        .chain(super::artifact_tools::definitions())
        .chain(super::page_tools::definitions())
        .chain(self.transcript_tools.iter().cloned())
        .chain(super::browser_tools::definitions())
        .collect()
    }
    fn call(
        &self,
        session: &SessionId,
        call: String,
        tool: String,
        arguments: Value,
        mut stop: watch::Receiver<bool>,
    ) -> BuiltInFuture {
        let service = self.service.get().cloned();
        let artifacts = self.artifacts.get().cloned();
        let source = ConversationId::new(session.as_str());
        let readers = self.readers.clone();
        let agents = self.agents.clone();
        Box::pin(async move {
            let (Some(service), Ok(source)) = (service, source) else {
                return failed("agent_tools_unavailable").into();
            };
            // Bounded per source, not across the server, so the readers grow
            // with the agents.
            let _reader = if tool == "subscribe" {
                match readers.try_acquire(&source) {
                    Some(permit) => Some(permit),
                    None => return failed("subscription_capacity").into(),
                }
            } else {
                None
            };
            let mut delivered = None;
            let result = if super::plan_tool::is_plan_tool(&tool) {
                match super::plan_tool::run(service, source, call, arguments, stop).await {
                    Ok(value) => answer(value),
                    Err(code) => failed(&code),
                }
            } else if super::post_tool::is_post_tool(&tool) {
                match super::post_tool::run(service, source, call, arguments, stop).await {
                    Ok(value) => answer(value),
                    Err(code) => failed(&code),
                }
            } else if super::linked_folder_tool::is_linked_folder_tool(&tool) {
                match super::linked_folder_tool::run(service, source, call, arguments, stop).await {
                    Ok(value) => answer(value),
                    Err(code) => failed(&code),
                }
            } else if super::project_tools::is_project_tool(&tool) {
                match super::project_tools::run(service, source, call, arguments, stop).await {
                    Ok(value) => answer(value),
                    Err(code) => failed(&code),
                }
            } else if super::change_tools::is_change_tool(&tool) {
                super::change_tools::run(service, source, call, tool, arguments, stop, failed).await
            } else if super::browser_tools::is_read_tool(&tool) {
                super::browser_tools::run_read(service, source, call, tool, arguments, stop).await
            } else if super::browser_tools::is_effect_tool(&tool) {
                match super::browser_tools::run_effect(
                    service, source, &call, &tool, arguments, &mut stop,
                )
                .await
                {
                    Ok(value) => answer(value),
                    Err(failure) => super::browser_tools::failed_with(&failure),
                }
            } else if super::transcript_tools::handles(&tool) {
                match super::transcript_tools::run(service, source, call, tool, arguments, stop)
                    .await
                {
                    Ok(value) => value,
                    Err(code) => failed(&code),
                }
            } else if super::artifact_tools::is_artifact_tool(&tool) {
                match super::artifact_tools::run(
                    service,
                    artifacts,
                    source,
                    call,
                    tool,
                    arguments,
                    stop,
                )
                .await
                {
                    Ok(value) => answer(value),
                    Err(code) => failed(&code),
                }
            } else if tool == PUBLISH_PAGE_TOOL {
                match super::page_tools::run(service, source, call, arguments, stop).await {
                    Ok(value) => answer(value),
                    Err(code) => failed(&code),
                }
            } else if tool == ASK_OWNER_TOOL {
                run_ask_owner(service, source, call, arguments, stop).await
            } else {
                if tool == "create_thread" && unlisted_agent(&agents.listed(), &arguments) {
                    return failed("invalid_request").into();
                }
                match run(
                    (service, artifacts),
                    source,
                    call,
                    tool,
                    arguments,
                    stop,
                    &mut delivered,
                )
                .await
                {
                    Ok(value) => answer(value),
                    Err(code) => failed(&code),
                }
            };
            // Only an answer that carries what was asked does anything once
            // delivered.
            if result["isError"] == true {
                delivered = None;
            }
            BuiltInAnswer { result, delivered }
        })
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Publish {
    path: String,
    #[serde(default, deserialize_with = "supplied")]
    name: Option<String>,
    #[serde(default, deserialize_with = "supplied")]
    artifact_id: Option<String>,
    #[serde(default, deserialize_with = "supplied")]
    base_version: Option<u32>,
    #[serde(default, deserialize_with = "supplied")]
    replace: Option<bool>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DirectoryPath {
    #[serde(default)]
    path: String,
    #[serde(default, deserialize_with = "supplied")]
    after: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DirectoryFile {
    path: String,
    #[serde(default, deserialize_with = "supplied")]
    offset: Option<usize>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DirectoryWrite {
    path: String,
    content: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Create {
    message: String,
    #[serde(default)]
    attach: Vec<String>,
    #[serde(default, deserialize_with = "supplied")]
    request_id: Option<String>,
    #[serde(default, deserialize_with = "supplied_agent")]
    agent: Option<AgentId>,
    #[serde(default, deserialize_with = "supplied")]
    model: Option<String>,
    #[serde(default, deserialize_with = "supplied")]
    effort: Option<String>,
    #[serde(default, deserialize_with = "supplied")]
    access: Option<String>,
    #[serde(default, rename = "where", deserialize_with = "supplied")]
    place: Option<String>,
}
impl Create {
    fn elsewhere(&self) -> bool {
        self.place.as_deref().is_some_and(|place| place != "here")
    }
    fn access(&self) -> Result<Option<ConversationApprovalMode>, String> {
        self.access
            .as_deref()
            .map(|access| match access {
                "ask" => Ok(ConversationApprovalMode::Ask),
                "auto" => Ok(ConversationApprovalMode::Auto),
                "full" => Ok(ConversationApprovalMode::Full),
                _ => Err("invalid_request".to_owned()),
            })
            .transpose()
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Send {
    thread_id: String,
    message: String,
    #[serde(default)]
    attach: Vec<String>,
    #[serde(default)]
    mode: SendMode,
    #[serde(default, deserialize_with = "supplied")]
    request_id: Option<String>,
}
/// Decoded only from its published string, never serde's map form of a variant.
#[derive(Clone, Copy, Default, Deserialize)]
#[serde(try_from = "String")]
enum SendMode {
    #[default]
    Queued,
    Steering,
    Passive,
}
impl TryFrom<String> for SendMode {
    type Error = &'static str;
    fn try_from(name: String) -> Result<Self, Self::Error> {
        [Self::Queued, Self::Steering, Self::Passive]
            .into_iter()
            .find(|mode| mode.name() == name)
            .ok_or("unknown send mode")
    }
}
impl SendMode {
    fn name(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Steering => "steering",
            Self::Passive => "passive",
        }
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Stop {
    thread_id: String,
    #[serde(default, deserialize_with = "supplied")]
    execution_id: Option<String>,
    #[serde(default, deserialize_with = "supplied")]
    request_id: Option<String>,
}
/// `read_window` takes nothing; an object with any field is refused.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Window {}
/// `arrange_window`: each field one change, in this order.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Arrange {
    #[serde(default, deserialize_with = "supplied")]
    sidebar: Option<Shown>,
    #[serde(default, deserialize_with = "supplied")]
    session_list: Option<Shown>,
    #[serde(default, deserialize_with = "supplied")]
    panel: Option<Shown>,
    #[serde(default, deserialize_with = "supplied")]
    view: Option<View>,
}
impl Arrange {
    fn actions(self) -> Vec<WindowAction> {
        let sides = [
            (WindowSide::Sidebar, self.sidebar),
            (WindowSide::SessionList, self.session_list),
            (WindowSide::Panel, self.panel),
        ];
        sides
            .into_iter()
            .filter_map(|(side, shown)| {
                shown.map(|shown| WindowAction::Show {
                    side,
                    open: matches!(shown, Shown::Open),
                })
            })
            .chain(self.view.map(|view| WindowAction::View(view.0)))
            .collect()
    }
}
/// "open" or "closed", decoded only from its published string.
#[derive(Clone, Copy, Deserialize)]
#[serde(try_from = "String")]
enum Shown {
    Open,
    Closed,
}
impl TryFrom<String> for Shown {
    type Error = &'static str;
    fn try_from(word: String) -> Result<Self, Self::Error> {
        match word.as_str() {
            "open" => Ok(Self::Open),
            "closed" => Ok(Self::Closed),
            _ => Err("not open or closed"),
        }
    }
}
#[derive(Clone, Copy, Deserialize)]
#[serde(try_from = "String")]
struct View(WindowView);
impl TryFrom<String> for View {
    type Error = &'static str;
    fn try_from(word: String) -> Result<Self, Self::Error> {
        [WindowView::Panes, WindowView::Agents]
            .into_iter()
            .find(|view| view.name() == word)
            .map(Self)
            .ok_or("unknown view")
    }
}
#[derive(Clone, Copy, Deserialize)]
#[serde(try_from = "String")]
struct Where(OpenPlace);
impl TryFrom<String> for Where {
    type Error = &'static str;
    fn try_from(word: String) -> Result<Self, Self::Error> {
        [
            OpenPlace::Beside,
            OpenPlace::Right,
            OpenPlace::Below,
            OpenPlace::Here,
        ]
        .into_iter()
        .find(|place| place.name() == word)
        .map(Self)
        .ok_or("unknown place")
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PanelTab {
    plugin: String,
    id: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct OpenThread {
    thread_id: String,
    #[serde(default, rename = "where", deserialize_with = "supplied")]
    place: Option<Where>,
}
/// `focus_pane` and `close_pane`: the thread whose pane it is.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Pane {
    thread_id: String,
}
/// `read_turn`: the turn whose origin to follow.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ReadTurn {
    thread_id: String,
    execution_id: String,
    #[serde(default, deserialize_with = "supplied")]
    earlier: Option<usize>,
}
/// `request_access`: raise the chat's access, by the owner's hand.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RequestAccess {
    /// Read as its published name, never serde's map form of an enum.
    access: String,
    reason: String,
}
impl RequestAccess {
    /// The ask as it is kept, under a key new to it, refused as `ask_owner`
    /// refuses a reason that is not one short line.
    fn kept(self) -> Result<(RaisedAccess, String, String), String> {
        let access = match self.access.as_str() {
            "auto" => RaisedAccess::Auto,
            "full" => RaisedAccess::Full,
            _ => return Err("invalid_request".into()),
        };
        let ask_id = uuid::Uuid::new_v4().simple().to_string();
        let reason = self.reason.trim().to_owned();
        access
            .ask(ask_id.clone(), reason.clone())
            .check()
            .map_err(|refusal| refusal.code().to_owned())?;
        Ok((access, ask_id, reason))
    }
}

/// `close_thread`: the calling agent's own thread, or one it created.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Close {
    #[serde(default, deserialize_with = "supplied")]
    thread_id: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Follow {
    thread_id: String,
    #[serde(default, deserialize_with = "supplied")]
    execution_id: Option<String>,
    #[serde(default, deserialize_with = "supplied")]
    after: Option<String>,
    #[serde(default, deserialize_with = "supplied")]
    replay: Option<bool>,
    #[serde(default, deserialize_with = "supplied")]
    wait_ms: Option<u64>,
    #[serde(default, deserialize_with = "supplied")]
    limit: Option<usize>,
}
/// The published agent enum is a decode constraint, refused before admission.
fn supplied_agent<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<AgentId>, D::Error> {
    let name = String::deserialize(deserializer)?;
    AgentId::parse(&name)
        .map(Some)
        .ok_or_else(|| serde::de::Error::custom("unknown agent"))
}
/// A window tool's arguments as the changes they ask, in order, and the
/// thread they name, for the admission's audit.
fn window_actions(
    tool: &str,
    arguments: Value,
) -> Result<(Vec<WindowAction>, Option<ConversationId>), String> {
    match tool {
        "arrange_window" => {
            let actions = parse::<Arrange>(arguments)?.actions();
            if actions.is_empty() {
                return Err("invalid_request".into());
            }
            Ok((actions, None))
        }
        "show_panel_tab" => {
            let tab = parse::<PanelTab>(arguments)?;
            let widget = WidgetRef::new(tab.plugin, tab.id).map_err(|_| "invalid_request")?;
            Ok((vec![WindowAction::PanelTab(widget)], None))
        }
        "open_thread" => {
            let open = parse::<OpenThread>(arguments)?;
            let conversation = thread(&open.thread_id)?;
            let place = open.place.map_or(OpenPlace::Beside, |place| place.0);
            Ok((
                vec![WindowAction::Open {
                    conversation: conversation.clone(),
                    place,
                }],
                Some(conversation),
            ))
        }
        "focus_pane" | "close_pane" => {
            let pane = parse::<Pane>(arguments)?;
            let conversation = thread(&pane.thread_id)?;
            let action = if tool == "focus_pane" {
                WindowAction::Focus(conversation.clone())
            } else {
                WindowAction::Close(conversation.clone())
            };
            Ok((vec![action], Some(conversation)))
        }
        _ => Err("unknown_tool".into()),
    }
}
fn thread(id: &str) -> Result<ConversationId, String> {
    ConversationId::new(id).map_err(|_| "invalid_request".into())
}
fn request(value: Option<String>, call: &str) -> Result<String, String> {
    let value = value.unwrap_or_else(|| call.into());
    if value.is_empty() || value.len() > 256 {
        return Err("invalid_request".into());
    }
    Ok(value)
}
/// Stable UUID defaults keep one logical retry bound to the original target.
pub(super) fn identity(source: &ConversationId, request: &str, purpose: &str) -> String {
    derived_id(&(source.to_string(), request, purpose))
}
struct SendIds {
    execution: String,
    report: String,
    report_action: String,
}
impl SendIds {
    fn of(source: &ConversationId, request: &str, prefix: &str) -> Self {
        Self {
            execution: identity(source, request, &format!("{prefix}execution")),
            report: identity(source, request, &format!("{prefix}report")),
            report_action: identity(source, request, &format!("{prefix}report-send")),
        }
    }

    fn first(source: &ConversationId, request: &str, generation: usize) -> Self {
        Self::of(source, request, &format!("first-{generation}-"))
    }
}

const LAST_FIRST_GENERATION: usize = 2;

fn report_of(source: &AgentToolSource, ids: &SendIds) -> ThreadReport {
    ThreadReport {
        parent: source.conversation().clone(),
        caller: ConversationCaller {
            action_id: ids.report_action.clone(),
            ..source.caller()
        },
        execution: ids.report.clone(),
    }
}

#[derive(Clone)]
struct Handed {
    text: String,
    words: Vec<SubmittedPersonWords>,
}

async fn queue_turn(
    service: &ConversationService,
    storage: Arc<dyn CreationStorage>,
    source: AgentToolSource,
    target: &ConversationId,
    ids: &SendIds,
    handed: Handed,
    mode: SubmissionMode,
) -> (
    Result<SubmittedCommand, MutationFailure<ConversationError>>,
    bool,
) {
    let answer = report_of(&source, ids);
    let registration = service
        .report_thread_turn(target.clone(), ids.execution.clone(), answer.clone())
        .await;
    let sending_caller = source.caller();
    let submitted = service
        .submit_agent_command(
            storage,
            target.clone(),
            source,
            ids.execution.clone(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: handed.text,
                person_words: handed.words,
                ..Default::default()
            },
            mode,
        )
        .await;
    if submitted.is_err() {
        let kept = match registration {
            ReportRegistration::Registered => {
                service
                    .settle_failed_thread_report(
                        target.clone(),
                        &ids.execution,
                        &ids.report,
                        &sending_caller,
                    )
                    .await
            }
            other => other.reports(),
        };
        return (submitted, kept);
    }
    let held = service
        .report_thread_turn(target.clone(), ids.execution.clone(), answer)
        .await;
    if held.reports() {
        service.look_for_reports(target.clone(), false).await;
    }
    (submitted, registration.reports() || held.reports())
}

struct FirstSent {
    execution: String,
    command: Option<MutationReceipt>,
    reports: bool,
}

async fn send_first(
    service: &ConversationService,
    storage: Arc<dyn CreationStorage>,
    source: &AgentToolSource,
    target: &ConversationId,
    request: &str,
    handed: Handed,
) -> Result<FirstSent, FirstUnsent> {
    for generation in 0..=LAST_FIRST_GENERATION {
        let ids = SendIds::first(source.conversation(), request, generation);
        let (answer, reports) = queue_turn(
            service,
            storage.clone(),
            source.step(&format!("first-{generation}")),
            target,
            &ids,
            handed.clone(),
            SubmissionMode::Queue,
        )
        .await;
        match service
            .settle_submission(target, &ids.execution, &answer)
            .await
        {
            SubmissionSettled::Taken => {
                return Ok(FirstSent {
                    execution: ids.execution,
                    command: answer.ok().map(|submitted| submitted.progress),
                    reports,
                });
            }
            SubmissionSettled::Conflict { .. } => {
                return Err(FirstUnsent::OtherText(
                    first_on_record(service, source.conversation(), target, request).await,
                ))
            }
            SubmissionSettled::Spent => {
                service.forget_thread_report(target, &ids.report).await;
            }
            SubmissionSettled::Gone => return Err(FirstUnsent::Gone),
            SubmissionSettled::Later => {
                return Err(FirstUnsent::Unconfirmed(match answer {
                    Err(error) => mutation(error),
                    Ok(_) => "command_unavailable".into(),
                }))
            }
        }
    }
    Err(FirstUnsent::Unconfirmed("command_unconfirmed".into()))
}

enum FirstUnsent {
    OtherText(Result<Option<String>, ConversationError>),
    Gone,
    Unconfirmed(String),
}

fn first_unsent(unsent: FirstUnsent, thread: &ConversationId, request: &str) -> String {
    match unsent {
        FirstUnsent::OtherText(first) => format!(
            "request_conflict: requestId {request} was used for another first message to \
             threadId {thread}; {}; use a new requestId for new work, or send_message to that \
             thread",
            on_record(first)
        ),
        FirstUnsent::Gone => format!(
            "first_message_not_sent: session_not_found; threadId {thread} made under \
             requestId {request} is gone, and nothing was sent to it"
        ),
        FirstUnsent::Unconfirmed(cause) => format!(
            "first_message_not_sent: {cause}; threadId {thread} was made under requestId \
             {request} and its first message is not confirmed: in this turn, call create_thread \
             again with the same requestId, message and attach (a retry never sends it twice), or \
             close_thread it"
        ),
    }
}

async fn first_on_record(
    service: &ConversationService,
    source: &ConversationId,
    thread: &ConversationId,
    request: &str,
) -> Result<Option<String>, ConversationError> {
    for generation in 0..=LAST_FIRST_GENERATION {
        let execution = SendIds::first(source, request, generation).execution;
        if service.execution_saved(thread, &execution).await? {
            return Ok(Some(execution));
        }
    }
    Ok(None)
}

fn on_record(first: Result<Option<String>, ConversationError>) -> String {
    match first {
        Ok(Some(execution)) => format!("its first message is on record as executionId {execution}"),
        Ok(None) => "it has no first message on record".into(),
        Err(_) => "whether its first message is on record could not be read".into(),
    }
}

async fn made_elsewhere(
    service: &ConversationService,
    source: &AgentToolSource,
    target: &ConversationId,
    request: &str,
) -> String {
    match service.conversation_exists(target).await {
        Ok(false) => format!(
            "request_conflict: requestId {request} was used with other arguments or in an \
             earlier turn and made no thread; use a new requestId"
        ),
        exists => {
            let first = match exists {
                Ok(_) => first_on_record(service, source.conversation(), target, request).await,
                Err(error) => Err(error),
            };
            format!(
                "request_conflict: requestId {request} already made threadId {target}, with \
                 other arguments or in an earlier turn; {}; use a new requestId for new work, \
                 or send_message to that thread",
                on_record(first)
            )
        }
    }
}

fn own_words_only() -> String {
    format!(
        "{OWN_WORDS_ONLY}: the person did not start this turn, so it can't pass on their words; \
         nothing was sent; say it in your own words, without attach"
    )
}

fn waits_for_person() -> String {
    format!(
        "{WAITS_FOR_PERSON}: the person has not written for {MOST_TURNS_WITHOUT_PERSON} turns; \
         nothing was sent; post what they should know, or ask them with ask_owner, and end your \
         turn"
    )
}

fn access_above_caller() -> String {
    format!(
        "{ACCESS_ABOVE_CALLER}: a thread starts at most at the access this chat runs at; nothing \
         was made; ask for less, or ask the person with request_access first"
    )
}

pub(super) const LINK_USE: &str = " Each thread's link opens it for the person. In your reply a threadId in backticks shows as the thread's title; to use words of your own instead, make them a Markdown link to that link, copied exactly, such as [the Safari fix](link). Use one or the other, not both.";

fn place_refused(why: &PlaceRefused) -> String {
    let why = why.0.trim_end_matches('.');
    format!("{PLACE_REFUSED}: {why}; nothing was made")
}

/// What `create_thread` answers when the agent already has as many threads
/// at work as it may (`subagents.maxLiveThreads`).
const NOT_YOUR_THREAD: &str = "not_your_thread: close_thread with a threadId closes only a thread this thread created; ask that thread to close itself";
const NOTE_TAKES_NO_WORDS: &str = "invalid_request: a passive note takes no attach; send it queued or steering, or leave attach out";
const MACHINE_TAKES_NO_WORDS: &str = "invalid_request: a thread on another machine takes no attach yet; quote what the person asked in your message; nothing was made or sent";
const THREAD_LIMIT: &str = "thread_limit_reached: this conversation already has as many threads at work as it may; threads made but not yet given work count too; inside this turn, close a thread, or wait with subscribe and its executionId until a busy thread finishes its turn, then create the next one; a turn a report starts cannot create threads";

pub(super) fn code(error: ConversationError) -> String {
    error_code(&error).as_str().into()
}
fn mutation(error: MutationFailure<ConversationError>) -> String {
    match error {
        MutationFailure::Target(error) => code(error),
        MutationFailure::Conflict => "request_conflict".into(),
        MutationFailure::Interrupted(_) => "command_unconfirmed".into(),
        MutationFailure::Storage(_) | MutationFailure::TaskFault(_) => "command_unavailable".into(),
    }
}
fn receipt_value(receipt: &MutationReceipt) -> Value {
    let stage = match receipt.stage() {
        MutationStage::Accepted => "accepted",
        MutationStage::Attempted => "attempted",
        MutationStage::Settled => "settled",
    };
    let outcome = receipt.outcome().map(|outcome| match outcome {
        MutationOutcome::Dispatched => "dispatched",
        MutationOutcome::Withdrawn => "withdrawn",
        MutationOutcome::Cancelled => "cancelled",
        MutationOutcome::AlreadyFinal => "alreadyFinal",
        MutationOutcome::NoEffect
        | MutationOutcome::RefusedBeforeAttempt
        | MutationOutcome::ModelChangedBeforeAttempt
        | MutationOutcome::AskChanged
        | MutationOutcome::AgentChangedBeforeAttempt => "noEffect",
        MutationOutcome::RefusedAfterSave => "refusedAfterSave",
        MutationOutcome::UnavailableAfterSave => "unavailableAfterSave",
    });
    json!({"stage":stage,"outcome":outcome})
}
fn creation_stage(stage: CreationStage) -> &'static str {
    match stage {
        CreationStage::Accepted => "accepted",
        CreationStage::Attempted => "attempted",
        CreationStage::Ready => "ready",
    }
}

fn unlisted_agent(listed: &nessa_types::agents::AgentRegistry, arguments: &Value) -> bool {
    arguments
        .get("agent")
        .and_then(Value::as_str)
        .and_then(AgentId::parse)
        .is_some_and(|agent| listed.get(agent).is_none())
}

async fn run(
    (service, artifacts): (ConversationService, Option<Arc<ChatArtifacts>>),
    source: ConversationId,
    call: String,
    tool: String,
    arguments: Value,
    stop: watch::Receiver<bool>,
    delivered: &mut Option<Box<dyn FnOnce() + std::marker::Send>>,
) -> Result<Value, String> {
    match tool.as_str() {
        "create_thread" => {
            let args: Create = parse(arguments)?;
            let access = args.access()?;
            let elsewhere = args.elsewhere();
            let effort = args
                .effort
                .clone()
                .map(EffortLevel::new)
                .transpose()
                .map_err(|_| code(ConversationError::InvalidInput))?;
            let request = request(args.request_id.clone(), &call)?;
            let target = thread(&identity(&source, &request, "thread"))?;
            let action = identity(&source, &request, "create");
            service
                .check_message(
                    &SendIds::first(&source, &request, 0).execution,
                    &args.message,
                )
                .map_err(code)?;
            if elsewhere && !args.attach.is_empty() {
                return Err(MACHINE_TAKES_NO_WORDS.into());
            }
            let source = service
                .admit_thread_start(
                    source,
                    call,
                    target.clone(),
                    AgentToolRequest {
                        logical: request.clone(),
                        command: action,
                    },
                    ThreadStart { access, elsewhere },
                    stop,
                )
                .await
                .map_err(|error| match error {
                    ConversationError::AccessAboveCaller => access_above_caller(),
                    ConversationError::PlaceRefused(why) => place_refused(&why),
                    error => code(error),
                })?;
            let words = match service.person_words(&source, &args.attach).await {
                Ok(words) => words,
                Err(refused) => {
                    return Err(match service.conversation_exists(&target).await {
                        Ok(true) => made_elsewhere(&service, &source, &target, &request).await,
                        _ => refused.code(),
                    })
                }
            };
            let storage = service.commands().ok_or("command_unavailable")?;
            let receipt = service
                .create_owned_thread(
                    source.step(CREATE_STEP),
                    target.clone(),
                    RequestedConversation {
                        agent: args.agent.map(RequestedAgent::Known),
                        model: args.model,
                        approval_mode: access,
                        environment: args.place.filter(|_| elsewhere),
                        channel: None,
                        begun_by: None,
                        fork: false,
                        effort,
                    },
                )
                .await
                .map_err(|error| match error {
                    CreationFailure::Target(ConversationError::PlaceRefused(why)) => {
                        Ok(place_refused(&why))
                    }
                    CreationFailure::Target(ConversationError::ThreadLimit) => {
                        Ok(THREAD_LIMIT.into())
                    }
                    CreationFailure::Target(error) => Ok(code(error)),
                    CreationFailure::Conflict => Err(()),
                    CreationFailure::Interrupted(_) => Ok("command_unconfirmed".into()),
                    CreationFailure::Storage(_) | CreationFailure::TaskFault(_) => {
                        Ok("command_unavailable".into())
                    }
                });
            let receipt = match receipt {
                Ok(receipt) => receipt,
                Err(Ok(refused)) => return Err(refused),
                Err(Err(())) => {
                    return Err(made_elsewhere(&service, &source, &target, &request).await)
                }
            };
            let first = send_first(
                &service,
                storage,
                &source,
                &target,
                &request,
                Handed {
                    text: args.message,
                    words,
                },
            )
            .await
            .map_err(|unsent| first_unsent(unsent, &target, &request))?;
            let mut made = json!({
                "threadId": target.to_string(),
                "link": target.address(),
                "requestId": request,
                "stage": creation_stage(receipt.stage()),
                "executionId": first.execution,
                "command": first.command.as_ref().map(receipt_value),
                "reportsBack": first.reports,
            });
            if let Some(placed) = service.placed_thread(&target).map_err(code)? {
                made["where"] = json!({
                    "machine": placed.machine,
                    "branch": placed.branch,
                    "folder": placed.folder,
                });
            }
            Ok(made)
        }
        "send_message" => {
            let args: Send = parse(arguments)?;
            if matches!(args.mode, SendMode::Passive) && !args.attach.is_empty() {
                return Err(NOTE_TAKES_NO_WORDS.into());
            }
            let target = thread(&args.thread_id)?;
            let request = request(args.request_id, &call)?;
            let ids = SendIds::of(&source, &request, "");
            let command = identity(&source, &request, "send");
            let source = service
                .admit_agent_message(
                    source,
                    call,
                    target.clone(),
                    AgentToolRequest {
                        logical: request.clone(),
                        command,
                    },
                    !args.attach.is_empty(),
                    stop,
                )
                .await
                .map_err(|error| match error {
                    ConversationError::WaitsForPerson => waits_for_person(),
                    ConversationError::OwnWordsOnly => own_words_only(),
                    error => code(error),
                })?;
            let mode = match args.mode {
                SendMode::Queued => SubmissionMode::Queue,
                SendMode::Steering => SubmissionMode::Steer,
                SendMode::Passive => {
                    let (note, state) = service
                        .leave_agent_note(&source, target.clone(), args.message)
                        .await
                        .map_err(code)?;
                    let state = match state {
                        NoteState::Recorded => "recorded",
                        NoteState::Pending => "pending",
                        NoteState::Assigned(_) => "assigned",
                        NoteState::Retired(_) => "retired",
                    };
                    return Ok(
                        json!({"threadId":target.to_string(),"link":target.address(),"requestId":request,"mode":"passive","messageId":note.id.as_str(),"acceptedAtMs":note.accepted_at_ms,"deliveryState":state}),
                    );
                }
            };
            let storage = service.commands().ok_or("command_unavailable")?;
            if !args.attach.is_empty() && service.placed_thread(&target).map_err(code)?.is_some() {
                return Err(MACHINE_TAKES_NO_WORDS.into());
            }
            let words = service
                .person_words(&source, &args.attach)
                .await
                .map_err(|refused| refused.code())?;
            let (submitted, reports) = queue_turn(
                &service,
                storage,
                source,
                &target,
                &ids,
                Handed {
                    text: args.message,
                    words,
                },
                mode,
            )
            .await;
            let submitted = submitted.map_err(mutation)?;
            Ok(
                json!({"threadId":target.to_string(),"link":target.address(),"requestId":request,"mode":args.mode.name(),"executionId":ids.execution,"command":receipt_value(&submitted.progress),"reportsBack":reports}),
            )
        }
        "stop_thread" => {
            let args: Stop = parse(arguments)?;
            let target = thread(&args.thread_id)?;
            let request = request(args.request_id, &call)?;
            let action = identity(&source, &request, "stop");
            let source = service
                .admit_agent_tool(
                    source,
                    call,
                    tool,
                    Some(target.clone()),
                    AgentToolRequest {
                        logical: request.clone(),
                        command: action,
                    },
                    stop,
                )
                .await
                .map_err(code)?;
            let caller = source.caller();
            let execution = match args.execution_id {
                Some(execution) => execution,
                None => service
                    .active_execution(target.clone(), caller.clone())
                    .await
                    .map_err(code)?
                    .ok_or("no_active_turn")?,
            };
            let stopped = service
                .stop_command(
                    service.commands().ok_or("command_unavailable")?,
                    target.clone(),
                    caller,
                    execution.clone(),
                )
                .await
                .map_err(mutation)?;
            Ok(
                json!({"threadId":target.to_string(),"requestId":request,"executionId":execution,"command":receipt_value(&stopped)}),
            )
        }
        "subscribe" => {
            let args: Follow = parse(arguments)?;
            let target = thread(&args.thread_id)?;
            // Waiting on a turn is the point of naming it: one call should do.
            let wait = args.wait_ms.unwrap_or(if args.execution_id.is_some() {
                MAX_WAIT_MS
            } else {
                0
            });
            let limit = args.limit.unwrap_or(DEFAULT_LIMIT);
            if wait > MAX_WAIT_MS
                || !(1..=MAX_LIMIT).contains(&limit)
                || (args.after.is_some() && args.replay.is_some())
                || (args.execution_id.is_some() && args.replay.is_some())
                || args
                    .execution_id
                    .as_ref()
                    .is_some_and(|execution| execution.is_empty() || execution.len() > 256)
            {
                return Err("invalid_request".into());
            }
            let action = identity(&source, &call, "subscribe");
            let mut control = SubscriptionControl::new(stop, wait, args.execution_id.clone());
            let admission = service.admit_agent_tool(
                source,
                call.clone(),
                tool,
                Some(target.clone()),
                AgentToolRequest {
                    logical: call,
                    command: action,
                },
                control.stop.clone(),
            );
            let source = match control.step(admission).await {
                Ok(result) => result.map_err(code)?,
                Err(ended) => return control.finish(&target, ended),
            };
            // While this call waits on the turn, its reply is this call's
            // to take, and the turn's report holds back.
            let awaited = args.execution_id.clone().map(|execution| {
                let held = service.await_thread_turn(&target, &execution, source.conversation());
                (execution, held)
            });
            let (value, whole) =
                follow(&service, target.clone(), source.caller(), args, control).await?;
            // The answer holds the turn's whole reply: once the caller has
            // it, a report would only repeat it. Until then the report stays
            // held, and an answer the caller never gets lets it go.
            if let (true, Some((execution, held))) = (whole, awaited) {
                *delivered = Some(Box::new(move || {
                    tokio::spawn(async move {
                        service
                            .claim_thread_report(&target, &execution, &source)
                            .await;
                        drop(held);
                    });
                }));
            }
            Ok(value)
        }
        "read_window" => {
            let _: Window = parse(arguments)?;
            let action = identity(&source, &call, "window");
            let source = service
                .admit_agent_tool(
                    source,
                    call.clone(),
                    tool,
                    None,
                    AgentToolRequest {
                        logical: call,
                        command: action,
                    },
                    stop,
                )
                .await
                .map_err(code)?;
            let reading = service.read_windows(&source.caller()).await.map_err(code)?;
            Ok(window_view(source.conversation(), &reading))
        }
        "arrange_window" | "show_panel_tab" | "open_thread" | "focus_pane" | "close_pane" => {
            // Decoded whole before admission: an off-schema argument is
            // refused without an audit record or a window asked.
            let (actions, target) = window_actions(&tool, arguments)?;
            let purpose = format!("window.{tool}");
            let action = identity(&source, &call, &purpose);
            let admitted = service
                .admit_agent_tool(
                    source,
                    call.clone(),
                    tool,
                    target,
                    AgentToolRequest {
                        logical: call.clone(),
                        command: action,
                    },
                    stop,
                )
                .await
                .map_err(code)?;
            let caller = admitted.caller();
            let mut changed = false;
            for action in actions {
                let done = service
                    .control_window(
                        &caller,
                        WindowControlVia::Agent {
                            source: admitted.conversation().clone(),
                            execution: admitted.execution().into(),
                            call: call.clone(),
                        },
                        WindowTarget::Showing(admitted.conversation()),
                        action,
                    )
                    .await
                    .map_err(|error: WindowControlError| error.code())?;
                changed |= done.changed;
            }
            let reading = service.read_windows(&caller).await.map_err(code)?;
            Ok(json!({
                "changed": changed,
                "window": window_view(admitted.conversation(), &reading),
            }))
        }
        READ_TURN_TOOL => {
            let args: ReadTurn = parse(arguments)?;
            if args
                .earlier
                .is_some_and(|earlier| earlier > MAX_EARLIER_TURNS)
            {
                return Err("invalid_request".into());
            }
            let target = thread(&args.thread_id)?;
            let action = identity(&source, &call, "read-turn");
            let source = service
                .admit_agent_tool(
                    source,
                    call.clone(),
                    tool,
                    Some(target.clone()),
                    AgentToolRequest {
                        logical: call,
                        command: action,
                    },
                    stop,
                )
                .await
                .map_err(code)?;
            let chain = service
                .read_turn_chain(
                    &source.caller(),
                    target,
                    args.execution_id,
                    args.earlier.unwrap_or(0),
                )
                .await
                .map_err(code)?;
            Ok(turn_chain(&chain))
        }
        PROJECT_RULES_TOOL => {
            let _: Window = parse(arguments)?;
            let action = identity(&source, &call, "project-rules");
            let source = service
                .admit_agent_tool(
                    source,
                    call.clone(),
                    tool,
                    None,
                    AgentToolRequest {
                        logical: call,
                        command: action,
                    },
                    stop,
                )
                .await
                .map_err(code)?;
            let (project_id, rules) = service
                .project_rules_for_agent(source.conversation())
                .await
                .map_err(code)?;
            Ok(json!({
                "projectId": project_id,
                "rules": rules
                    .into_iter()
                    .map(|rule| json!({
                        "id": rule.id,
                        "rev": rule.rev,
                        "text": rule.text,
                    }))
                    .collect::<Vec<_>>(),
            }))
        }
        DECISION_SCREEN_TOOL => {
            let args: decision_helper_tools::Screen = parse(arguments)?;
            let action = identity(&source, &call, "decision-screen");
            let source = service
                .admit_agent_tool(
                    source,
                    call.clone(),
                    tool,
                    None,
                    AgentToolRequest {
                        logical: call,
                        command: action,
                    },
                    stop,
                )
                .await
                .map_err(code)?;
            let outcome = service
                .decision_screen(
                    source.conversation(),
                    &source.caller(),
                    DecisionScreenInput {
                        ask_id: args.ask_id,
                        verdict: args.verdict.kind(),
                        stakes: args.stakes.map(|stakes| stakes.name().to_owned()),
                        why_you: args.why_you,
                        return_reason: args.return_reason,
                        choice: args.choice,
                        answer_reason: args.answer_reason,
                        prediction_option: args.prediction.as_ref().map(|p| p.option),
                        prediction_confidence: args.prediction.and_then(|p| p.confidence),
                        note: args.note,
                    },
                )
                .await
                .map_err(code)?;
            Ok(match outcome {
                DecisionScreenOutcome::Surfaced { shown_at_ms } => {
                    json!({ "status": "surfaced", "shownAtMs": shown_at_ms })
                }
                DecisionScreenOutcome::Returned => json!({ "status": "returned" }),
                DecisionScreenOutcome::Answered => json!({ "status": "answered" }),
                DecisionScreenOutcome::NotAllowed => json!({
                    "status": "not_allowed",
                    "next": "Call decision_screen again with verdict surface.",
                }),
                DecisionScreenOutcome::DroppedLate => json!({ "status": "dropped_late" }),
            })
        }
        HELPER_READ_PROJECT_CONTEXT_TOOL => {
            let args: decision_helper_tools::ReadContext = parse(arguments)?;
            let asking_conv = args
                .asking_conversation_id
                .as_deref()
                .map(|raw| ConversationId::new(raw).map_err(|_| "invalid_request".to_owned()))
                .transpose()?;
            let action = identity(&source, &call, "helper-read-project-context");
            let source = service
                .admit_agent_tool(
                    source,
                    call.clone(),
                    tool,
                    None,
                    AgentToolRequest {
                        logical: call,
                        command: action,
                    },
                    stop,
                )
                .await
                .map_err(code)?;
            service
                .helper_read_project_context(source.conversation(), &source.caller(), asking_conv)
                .await
                .map(helper_answers::fitted_context)
                .map_err(code)
        }
        HELPER_READ_CHAT_TOOL => {
            let args: decision_helper_tools::ReadChat = parse(arguments)?;
            let target = ConversationId::new(&args.conversation_id)
                .map_err(|_| "invalid_request".to_owned())?;
            let action = identity(&source, &call, "helper-read-chat");
            let source = service
                .admit_agent_tool(
                    source,
                    call.clone(),
                    tool,
                    None,
                    AgentToolRequest {
                        logical: call,
                        command: action,
                    },
                    stop,
                )
                .await
                .map_err(code)?;
            service
                .helper_read_chat(source.conversation(), &source.caller(), target, args.limit)
                .await
                .map(helper_answers::fitted_chat)
                .map_err(code)
        }
        HELPER_LIST_PROJECT_ARTIFACTS_TOOL => {
            let args: decision_helper_tools::ListArtifacts = parse(arguments)?;
            let target = args
                .conversation_id
                .as_deref()
                .map(|raw| ConversationId::new(raw).map_err(|_| "invalid_request".to_owned()))
                .transpose()?;
            let action = identity(&source, &call, "helper-list-project-artifacts");
            let source = service
                .admit_agent_tool(
                    source,
                    call.clone(),
                    tool,
                    None,
                    AgentToolRequest {
                        logical: call,
                        command: action,
                    },
                    stop,
                )
                .await
                .map_err(code)?;
            service
                .helper_list_project_artifacts(source.conversation(), &source.caller(), target)
                .await
                .map_err(code)
        }
        HELPER_READ_PROJECT_ARTIFACT_TOOL => {
            let args: decision_helper_tools::ReadArtifact = parse(arguments)?;
            let target = ConversationId::new(&args.conversation_id)
                .map_err(|_| "invalid_request".to_owned())?;
            let action = identity(&source, &call, "helper-read-project-artifact");
            let source = service
                .admit_agent_tool(
                    source,
                    call.clone(),
                    tool,
                    None,
                    AgentToolRequest {
                        logical: call,
                        command: action,
                    },
                    stop,
                )
                .await
                .map_err(code)?;
            service
                .helper_read_project_artifact(
                    source.conversation(),
                    &source.caller(),
                    target,
                    args.artifact_id,
                    args.version,
                )
                .await
                .map(helper_answers::fitted_artifact)
                .map_err(code)
        }
        HELPER_NOTES_EDIT_TOOL => {
            let args: decision_helper_tools::EditNotes = parse(arguments)?;
            let cmd = identity(&source, &call, "helper-notes-edit");
            let source = service
                .admit_agent_tool(
                    source,
                    call.clone(),
                    tool,
                    None,
                    AgentToolRequest {
                        logical: call,
                        command: cmd,
                    },
                    stop,
                )
                .await
                .map_err(code)?;
            service
                .helper_notes_edit(
                    source.conversation(),
                    &source.caller(),
                    HelperNotesEditInput {
                        action: args.action.name().to_owned(),
                        note_id: args.note_id,
                        text: args.text,
                        source_label: args.source,
                        topic: args.topic,
                        source_ask_id: args.source_ask_id,
                    },
                )
                .await
                .map_err(code)
        }
        HELPER_PROPOSE_RULE_TOOL => {
            let args: decision_helper_tools::ProposeRule = parse(arguments)?;
            let cmd = identity(&source, &call, "helper-propose-rule");
            let source = service
                .admit_agent_tool(
                    source,
                    call.clone(),
                    tool,
                    None,
                    AgentToolRequest {
                        logical: call,
                        command: cmd,
                    },
                    stop,
                )
                .await
                .map_err(code)?;
            service
                .helper_propose_rule(
                    source.conversation(),
                    &source.caller(),
                    HelperProposeRuleInput {
                        text: args.text,
                        rule_id: args.rule_id,
                        base_rev: args.base_rev,
                        ask_id: args.ask_id,
                        label: args.label,
                    },
                )
                .await
                .map_err(code)
        }
        REQUEST_ACCESS_TOOL => {
            let (access, ask_id, reason) = parse::<RequestAccess>(arguments)?.kept()?;
            let action = identity(&source, &call, "request-access");
            let source = service
                .admit_agent_tool(
                    source,
                    call.clone(),
                    tool,
                    None,
                    AgentToolRequest {
                        logical: call,
                        command: action,
                    },
                    stop,
                )
                .await
                .map_err(code)?;
            match service
                .request_access(
                    source.conversation(),
                    source.asked_of(),
                    access,
                    ask_id.clone(),
                    reason,
                )
                .await
                .map_err(code)?
            {
                AccessRequestOutcome::Held => Err("access_held".to_owned()),
                AccessRequestOutcome::Asked => Ok(json!({
                    "asked": true,
                    "askId": ask_id,
                    "next": "The person's answer arrives as their next message in this conversation. \"Approve\" is their answer, not proof of the access: your next commands show what you may do. End your turn now.",
                })),
            }
        }
        PUBLISH_FILE_TOOL => {
            let args: Publish = parse(arguments)?;
            let action = identity(&source, &call, "publish");
            let source = service
                .admit_agent_tool(
                    source,
                    call.clone(),
                    tool,
                    None,
                    AgentToolRequest {
                        logical: call,
                        command: action,
                    },
                    stop,
                )
                .await
                .map_err(code)?;
            let over = match (args.artifact_id, args.base_version) {
                (None, None) if args.replace.is_none() => None,
                (Some(artifact), Some(base_version)) => Some(PublishOver {
                    artifact: ArtifactId::parse(&artifact)
                        .map_err(|_| "invalid_request".to_owned())?,
                    base_version,
                    replace: args.replace.unwrap_or(false),
                }),
                (None, None) | (Some(_), None) => return Err("replace_required".to_owned()),
                (None, Some(_)) => return Err("invalid_request".to_owned()),
            };
            let artifacts = artifacts.ok_or_else(|| "publish_unavailable".to_owned())?;
            let chat_source = super::artifact_tools::agent_source(&source);
            let published = artifacts
                .publish_file(chat_source, &args.path, args.name, over)
                .await
                .map_err(|error| error.code().to_owned())?;
            Ok(json!({
                "artifactId": published.written.id.to_string(),
                "version": published.written.version,
                "name": published.name,
                "digest": published.digest.to_string(),
                "size": published.size,
                "mediaType": published.media_type.as_str(),
            }))
        }
        "directory_list" | "directory_read" | "directory_write" => {
            let (request, from) = match tool.as_str() {
                "directory_list" => {
                    let args: DirectoryPath = parse(arguments)?;
                    (
                        DirectoryToolRequest::List { path: args.path },
                        Page::After(args.after),
                    )
                }
                "directory_read" => {
                    let args: DirectoryFile = parse(arguments)?;
                    (
                        DirectoryToolRequest::Read { path: args.path },
                        Page::Offset(args.offset.unwrap_or(0)),
                    )
                }
                _ => {
                    let args: DirectoryWrite = parse(arguments)?;
                    let request = DirectoryToolRequest::Write {
                        path: args.path,
                        content: args.content,
                    };
                    (request, Page::Offset(0))
                }
            };
            match (
                service
                    .directory_tool(&source, &call, request, stop)
                    .await?,
                from,
            ) {
                (DirectoryToolAnswer::Listed(entries), Page::After(after)) => {
                    Ok(listed_page(&entries, after.as_deref()))
                }
                (DirectoryToolAnswer::Read(bytes), Page::Offset(offset)) => {
                    let text = String::from_utf8(bytes).map_err(|_| "not_text".to_owned())?;
                    read_page(&text, offset)
                }
                (DirectoryToolAnswer::Written, _) => Ok(json!({"written": true})),
                _ => Err("directory_unavailable".to_owned()),
            }
        }
        "close_thread" => {
            let args: Close = parse(arguments)?;
            let target = args.thread_id.as_deref().map(thread).transpose()?;
            let target = target.filter(|target| target != &source);
            let action = identity(&source, &call, "close");
            let source = service
                .admit_agent_tool(
                    source,
                    call.clone(),
                    tool,
                    target.clone(),
                    AgentToolRequest {
                        logical: call,
                        command: action,
                    },
                    stop,
                )
                .await
                // Given another thread, a refusal is the policy's answer that
                // it is not this thread's to close.
                .map_err(|error| match error {
                    ConversationError::NotFound if target.is_some() => NOT_YOUR_THREAD.to_owned(),
                    error => code(error),
                })?;
            if let Some(target) = target {
                service
                    .close_created_thread(source.conversation(), &target)
                    .await
                    .map_err(code)?;
                return Ok(json!({"threadId": target.to_string(), "closing": true}));
            }
            service
                .close_after_turn(source.conversation())
                .await
                .map_err(code)?;
            Ok(json!({"threadId": source.conversation().to_string(), "closing": true}))
        }
        _ => Err("unknown_tool".into()),
    }
}
/// The most one tool answer's JSON text may take.
pub(super) const MAX_ANSWER_BYTES: usize = 32 * 1024;
/// The most UTF-8 bytes of one relayed turn's said in a `read_turn` answer.
/// The turn the chain starts at gets what the answer has left.
const RELAYED_SAID_BYTES: usize = 2 * 1024;
/// The most UTF-8 bytes of one of the person's earlier messages in an answer.
const EARLIER_SAID_BYTES: usize = 4 * 1024;
/// A `read_turn` answer: each turn, newest first, where the chain ends, and
/// the person's earlier messages when asked for. `startedBy` names the
/// start's origin when the chain reached it, so the one fact an agent asks
/// for is one field.
fn turn_chain(chain: &TurnChain) -> Value {
    let reached = chain.end == ChainEnd::Start;
    let count = chain.turns.len();
    let mut entries: Vec<Value> = chain
        .turns
        .iter()
        .enumerate()
        .map(|(index, turn)| {
            let start = reached && index + 1 == count;
            turn_entry(
                turn,
                if start {
                    usize::MAX
                } else {
                    RELAYED_SAID_BYTES
                },
            )
        })
        .collect();
    let ended = match chain.end {
        ChainEnd::Start => "start",
        ChainEnd::Cut => "cut",
        ChainEnd::Unreadable => "unreadable",
    };
    let started_by = reached
        .then(|| chain.turns.last())
        .flatten()
        .map(|turn| match turn.origin {
            TurnOrigin::Person { .. } => "person",
            TurnOrigin::Grant { .. } => "grant",
            TurnOrigin::App { .. } => "app",
            TurnOrigin::Plugin { .. } => "plugin",
            TurnOrigin::Event { .. } => "event",
            TurnOrigin::Workflow { .. } => "workflow",
            TurnOrigin::AutoPick => "autoPick",
            TurnOrigin::DecisionHelper => "helper",
            TurnOrigin::Internal | TurnOrigin::Nudge { .. } => "internal",
            TurnOrigin::Agent { .. }
            | TurnOrigin::Resumed { .. }
            | TurnOrigin::Continued { .. } => "agent",
        });
    let mut earlier: Vec<Value> = chain
        .earlier
        .iter()
        .map(|turn| turn_entry(turn, EARLIER_SAID_BYTES))
        .collect();
    let answer = |entries: &[Value], earlier: &[Value]| {
        let mut answer = json!({"turns": entries, "ended": ended, "startedBy": started_by, "mostTurns": MAX_TURN_HOPS});
        if !earlier.is_empty() {
            answer["earlier"] = json!(earlier);
        }
        answer
    };
    // Escaping can make the text several times its bytes, so the cuts are
    // made against the serialized answer. The start's own words are the
    // point: cut the person's earlier messages first, then the relays, and
    // the start's words last, each time halving the longest in that group.
    let relays = if reached {
        count.saturating_sub(1)
    } else {
        count
    };
    loop {
        let current = answer(&entries, &earlier);
        if fits(&current) {
            return current;
        }
        let longest = |group: &[Value]| -> Option<usize> {
            group
                .iter()
                .enumerate()
                .map(|(index, entry)| (index, entry["said"].as_str().map_or(0, str::len)))
                .filter(|(_, len)| *len > 0)
                .max_by_key(|(_, len)| *len)
                .map(|(index, _)| index)
        };
        let entry = if let Some(index) = longest(&earlier) {
            &mut earlier[index]
        } else if let Some(index) = longest(&entries[..relays]) {
            &mut entries[index]
        } else if let Some(index) = longest(&entries[relays..]) {
            &mut entries[relays + index]
        } else {
            // Only the ids and origins are left, which always fit.
            return current;
        };
        let said = entry["said"].as_str().unwrap_or_default();
        let (said, _) = cut_text(said, said.len() / 2);
        entry["said"] = json!(said);
        entry["saidCut"] = json!(true);
    }
}
/// One turn of a `read_turn` answer, its said cut to `room` bytes.
fn turn_entry(turn: &TurnReading, room: usize) -> Value {
    let (said, cut) = cut_text(&turn.said, room);
    let mut entry = json!({
        "threadId": turn.thread.to_string(),
        "executionId": turn.execution,
        "said": said,
    });
    if cut {
        entry["saidCut"] = json!(true);
    }
    entry["origin"] = json!(turn.origin.kind());
    match &turn.origin {
        TurnOrigin::Person { device } => entry["device"] = json!(device.name()),
        TurnOrigin::Grant { grant, device } => {
            entry["grant"] = json!(grant);
            entry["device"] = json!(device.name());
        }
        TurnOrigin::Continued { execution }
        | TurnOrigin::Resumed { execution }
        | TurnOrigin::Nudge { execution } => {
            entry["from"] = json!({"threadId": turn.thread.to_string(), "executionId": execution});
        }
        TurnOrigin::Event { source } => entry["event"] = json!({"source": source}),
        TurnOrigin::Workflow { workflow } => entry["workflow"] = json!(workflow),
        TurnOrigin::Plugin { app } => entry["plugin"] = json!(app),
        TurnOrigin::Agent { thread, execution } => {
            entry["from"] = json!({"threadId": thread, "executionId": execution});
        }
        TurnOrigin::App { server, tool } => entry["app"] = json!({"server": server, "tool": tool}),
        TurnOrigin::AutoPick | TurnOrigin::DecisionHelper | TurnOrigin::Internal => {}
    }
    entry
}
/// `text` cut at a character boundary to at most `most` bytes, and whether it was.
fn cut_text(text: &str, most: usize) -> (String, bool) {
    if text.len() <= most {
        return (text.to_owned(), false);
    }
    let mut end = most;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    (text[..end].to_owned(), true)
}
pub(super) fn fits(value: &Value) -> bool {
    answer_pages::fits_in(MAX_ANSWER_BYTES, value)
}

/// Where a directory answer starts: past an entry name, or at a byte.
enum Page {
    After(Option<String>),
    Offset(usize),
}

fn listed_page(
    entries: &[nessa_conversation::application::DirectoryEntry],
    after: Option<&str>,
) -> Value {
    answer_pages::listed_page(MAX_ANSWER_BYTES, entries, after)
}

pub(super) fn read_page(text: &str, offset: usize) -> Result<Value, String> {
    read_page_into(text, offset, &json!({}))
}

pub(super) fn read_page_into(text: &str, offset: usize, base: &Value) -> Result<Value, String> {
    answer_pages::read_page(MAX_ANSWER_BYTES, text, offset, base)
}

/// `read_window`, as the agent reads it: every window, the most recently
/// published first, every pane with its place in words, and where the asking
/// conversation is shown. Where it is shown more than once, `you` names the
/// focused pane if one is, else the first. A window showing the overview or a
/// widget over its panes has them `covered`, and so is `you` there. Windows
/// past what one tool result holds are left out and counted in `more`, the
/// ones showing the asking conversation kept first.
fn window_view(source: &ConversationId, reading: &WindowReading) -> Value {
    let mut you: Option<Value> = None;
    let mut views: Vec<(bool, Value)> = Vec::new();
    for (index, published) in reading.windows.iter().enumerate() {
        let window = &published.window;
        let covered = !matches!(window.showing(), WindowShowing::Panes);
        let mut mine_here = false;
        let panes: Vec<Value> = window
            .places()
            .into_iter()
            .map(|place| {
                let mut pane = json!({
                    "pane": place.number,
                    "position": place.position,
                    "column": place.column,
                    "row": place.row,
                    "widthPercent": place.column_width_percent,
                    "heightPercent": place.pane.height_percent(),
                    "focused": place.pane.focused(),
                    "kind": place.pane.content().kind(),
                });
                match place.pane.content() {
                    PaneContent::Conversation(id) => {
                        pane["threadId"] = json!(id.to_string());
                        let mine = id == source;
                        pane["you"] = json!(mine);
                        match reading.conversations.get(id) {
                            Some(PaneConversation::Shown {
                                title,
                                agent,
                                model,
                            }) => {
                                pane["title"] = json!(title);
                                pane["agent"] = json!(agent.as_ref().map(AgentId::name));
                                pane["model"] = json!(model);
                            }
                            _ => pane["available"] = json!(false),
                        }
                        let better = you
                            .as_ref()
                            .is_none_or(|held| held["focused"] == false && place.pane.focused());
                        if mine && better {
                            you = Some(json!({
                                "threadId": source.to_string(),
                                "shown": true,
                                "window": index + 1,
                                "pane": place.number,
                                "position": place.position,
                                "focused": place.pane.focused(),
                                "covered": covered,
                            }));
                        }
                        mine_here |= mine;
                    }
                    PaneContent::Draft | PaneContent::Terminal => {}
                    PaneContent::App(view) => {
                        pane["app"] = json!({"id": view.app(), "view": view.view()});
                    }
                    PaneContent::Widget(widget) => {
                        pane["widget"] = json!({"plugin": widget.plugin(), "id": widget.id()});
                    }
                }
                pane
            })
            .collect();
        let mut view = json!({
            "window": index + 1,
            "arrangement": window.arrangement().name(),
            "sidebar": open(window.sidebar()),
            "sessionList": open(window.session_list()),
            "showing": window.showing().name(),
            "covered": covered,
            "panel": panel_words(window.panel()),
            "panes": panes,
        });
        if let WindowShowing::Widget(widget) = window.showing() {
            view["widget"] = json!({"plugin": widget.plugin(), "id": widget.id()});
        }
        views.push((mine_here, view));
    }
    let you = you.unwrap_or_else(|| json!({"threadId": source.to_string(), "shown": false}));
    // Kept in order, the asking conversation's windows first, while they fit.
    let total = views.len();
    let mut windows = Vec::new();
    let mut room = WINDOW_BYTES.saturating_sub(you.to_string().len());
    for (_, view) in views
        .iter()
        .filter(|(mine, _)| *mine)
        .chain(views.iter().filter(|(mine, _)| !*mine))
    {
        let size = view.to_string().len() + 1;
        if size > room {
            continue;
        }
        room -= size;
        windows.push(view.clone());
    }
    windows.sort_by_key(|view| view["window"].as_u64());
    let more = total - windows.len();
    let mut value = json!({"you": you, "windows": windows});
    if more > 0 {
        value["more"] = json!(more);
    }
    value
}
/// What `read_window` lists, in bytes of JSON: room under the 32 KiB of text
/// a tool result may be (`answer`).
const WINDOW_BYTES: usize = 30 * 1024;
/// The focused chat's panel, in the words `read_window` uses for the side columns.
fn panel_words(panel: &WindowPanel) -> Value {
    let mut value = json!({
        "open": open(panel.open()),
        "tabs": panel
            .tabs()
            .iter()
            .map(|tab| json!({"plugin": tab.plugin(), "id": tab.id()}))
            .collect::<Vec<_>>(),
    });
    if let Some(front) = panel.front() {
        value["front"] = json!({"plugin": front.plugin(), "id": front.id()});
    }
    value
}
fn open(drawn: bool) -> &'static str {
    if drawn {
        "open"
    } else {
        "closed"
    }
}
pub(super) fn answer(value: Value) -> Value {
    let text = serde_json::to_string(&value).expect("JSON serializes");
    if text.len() > MAX_ANSWER_BYTES {
        return failed("tool_result_too_large");
    }
    json!({"content":[{"type":"text","text":text}],"structuredContent":value,"isError":false})
}
fn failed(code: &str) -> Value {
    failed_value(json!({"error":code}))
}
fn failed_value(value: Value) -> Value {
    json!({"content":[{"type":"text","text":value.to_string()}],"structuredContent":value,"isError":true})
}
async fn run_ask_owner(
    service: ConversationService,
    source: ConversationId,
    call: String,
    arguments: Value,
    stop: watch::Receiver<bool>,
) -> Value {
    let ask = match parse::<Ask>(arguments).and_then(Ask::kept) {
        Ok(ask) => ask,
        Err(code) => return failed(&code),
    };
    let action = identity(&source, &call, "ask-owner");
    let source = match service
        .admit_agent_tool(
            source,
            call.clone(),
            ASK_OWNER_TOOL.to_owned(),
            None,
            AgentToolRequest {
                logical: call,
                command: action,
            },
            stop,
        )
        .await
    {
        Ok(source) => source,
        Err(error) => return failed(&code(error)),
    };
    let id = ask.ask_id.clone();
    match service
        .ask_owner(source.conversation(), source.asked_of(), ask)
        .await
    {
        Ok(()) => answer(json!({
            "asked": true,
            "askId": id,
            "next": "The person's answer arrives as their next message in this conversation. End your turn now.",
        })),
        Err(ConversationError::StaleRuleBasis(refusal)) => {
            failed_value(format_stale_rule_basis(&refusal))
        }
        Err(error) => failed(&code(error)),
    }
}

#[derive(Clone, Copy)]
enum SubscriptionEnd {
    Cancelled,
    Deadline,
}

/// Every awaited observation phase shares source cancellation and a deadline.
/// The preparation budget begins before source admission, not after reader open.
struct SubscriptionControl {
    stop: watch::Receiver<bool>,
    prepare_by: Instant,
    wait_by: Option<Instant>,
    wait_ms: u64,
    /// The furthest point read, where a call ended by its deadline resumes.
    checkpoint: Option<CommittedEventCursor>,
    /// The checkpoint is short of the head: more is waiting.
    behind: bool,
    /// The turn this call waits on, if it names one.
    execution: Option<String>,
    /// The last look at that turn could not read its history.
    unreadable: bool,
}
impl SubscriptionControl {
    fn new(stop: watch::Receiver<bool>, wait_ms: u64, execution: Option<String>) -> Self {
        Self {
            stop,
            prepare_by: clock::now() + SUBSCRIPTION_SETUP_TIMEOUT,
            wait_by: None,
            wait_ms,
            checkpoint: None,
            behind: false,
            execution,
            unreadable: false,
        }
    }
    async fn step<T>(&mut self, work: impl Future<Output = T>) -> Result<T, SubscriptionEnd> {
        self.step_until(work, self.wait_by.unwrap_or(self.prepare_by))
            .await
    }
    async fn step_until<T>(
        &mut self,
        work: impl Future<Output = T>,
        by: Instant,
    ) -> Result<T, SubscriptionEnd> {
        if *self.stop.borrow() {
            return Err(SubscriptionEnd::Cancelled);
        }
        tokio::select! {
            biased;
            _ = self.stop.changed() => Err(SubscriptionEnd::Cancelled),
            _ = clock::sleep_until(by) => Err(SubscriptionEnd::Deadline),
            result = work => Ok(result),
        }
    }
    /// Everything up to `cursor` is read, and the wait for more begins.
    fn idle(&mut self, cursor: CommittedEventCursor) {
        self.checkpoint = Some(cursor);
        self.behind = false;
        let wait_ms = self.wait_ms;
        self.wait_by
            .get_or_insert_with(|| clock::now() + Duration::from_millis(wait_ms));
    }
    /// Everything up to `cursor` is read, and more is waiting after it.
    fn read_to(&mut self, cursor: CommittedEventCursor) {
        self.checkpoint = Some(cursor);
        self.behind = true;
    }
    fn waited_out(&self) -> bool {
        self.wait_by.is_some_and(|by| clock::now() >= by)
    }
    fn finish(&self, target: &ConversationId, ended: SubscriptionEnd) -> Result<Value, String> {
        match ended {
            SubscriptionEnd::Cancelled => Err("cancelled".into()),
            // A history unreadable to the last look says nothing about the
            // turn: an unfinished answer would be a guess.
            SubscriptionEnd::Deadline if self.execution.is_some() && self.unreadable => {
                Err(code(ConversationError::Unavailable))
            }
            SubscriptionEnd::Deadline => match &self.checkpoint {
                Some(cursor) => {
                    let mut value = json!({"threadId":target.to_string(),"events":[],"cursor":cursor.encode(),"more":self.behind,"timedOut":self.wait_ms>0 || self.behind});
                    if let Some(execution) = &self.execution {
                        value["turn"] = json!({"executionId":execution,"finished":false});
                    }
                    Ok(value)
                }
                None => Err("event_source_preparing".into()),
            },
        }
    }
}

/// One retained reader per call. Cancellation drops its local future; physical
/// SDK read ownership and admitted source audit delivery retain their own owners.
/// Also says whether the answer holds the whole reply of the turn it names.
async fn follow(
    service: &ConversationService,
    target: ConversationId,
    caller: ConversationCaller,
    args: Follow,
    mut control: SubscriptionControl,
) -> Result<(Value, bool), String> {
    let value = observe(service, &target, &caller, args, &mut control).await?;
    // This is the publication admission point for Page, Idle, and a retained
    // checkpoint at the observation deadline. An expired wait cannot certify
    // current access; final authorization has a separate bounded attempt.
    match control
        .step_until(
            service.authorize_read(&target, &caller),
            clock::now() + SUBSCRIPTION_SETUP_TIMEOUT,
        )
        .await
    {
        Ok(result) => result.map_err(code)?,
        Err(SubscriptionEnd::Cancelled) => return Err("cancelled".into()),
        Err(SubscriptionEnd::Deadline) => return Err(code(ConversationError::Unavailable)),
    }
    let turn = &value["turn"];
    let whole = control.execution.is_some()
        && turn["finished"] == true
        && turn["replyCut"] == false
        && fits(&value);
    Ok((value, whole))
}

async fn observe(
    service: &ConversationService,
    target: &ConversationId,
    caller: &ConversationCaller,
    args: Follow,
    control: &mut SubscriptionControl,
) -> Result<Value, String> {
    let limit = args.limit.unwrap_or(DEFAULT_LIMIT);
    let session = SessionId::new(target.to_string()).map_err(|_| "invalid_request")?;
    let start = match args.after {
        Some(token) => EventStart::After(CommittedEventCursor::decode(&session, &token).map_err(
            |error| event_error_code(&ConversationEventError::Events(error)).to_owned(),
        )?),
        None if args.replay.unwrap_or(false) => EventStart::Beginning,
        None => EventStart::Now,
    };
    let mut progress = EventProgress::new(&start);
    let mut looks = TurnLooks::default();
    let limits =
        EventReadLimits::new(limit.min(16), 256 * 1024 * 1024).map_err(|_| "invalid_request")?;
    let opening = service.open_events(target.clone(), caller.clone(), start);
    let mut reader = match control.step(opening).await {
        Ok(result) => result.map_err(|error| event_error_code(&error).to_owned())?,
        Err(ended) => return control.finish(target, ended),
    };
    loop {
        match control.step(service.authorize_read(target, caller)).await {
            Ok(result) => result.map_err(code)?,
            Err(ended) => return control.finish(target, ended),
        }
        let read = match control.step(reader.read(limits)).await {
            // Every physical read worker is busy: a moment's wait, not a
            // refusal, within this call's own deadline.
            Ok(Err(EventReadError::Capacity)) => {
                if let Err(ended) = control.step(clock::sleep(READ_RETRY)).await {
                    return control.finish(target, ended);
                }
                continue;
            }
            Ok(result) => result.map_err(|error| {
                event_error_code(&ConversationEventError::Events(error)).to_owned()
            })?,
            Err(ended) => return control.finish(target, ended),
        };
        progress
            .accept(&read)
            .map_err(|error| event_error_code(&ConversationEventError::Events(error)).to_owned())?;
        match read {
            EventRead::Preparing => tokio::task::yield_now().await,
            EventRead::Page(page) => {
                validate_event_cursor(target, page.next())
                    .map_err(|error| event_error_code(&error).to_owned())?;
                validate_event_cursor(target, page.captured_head())
                    .map_err(|error| event_error_code(&error).to_owned())?;
                let mut events = project_events(target, page.events())
                    .map_err(|error| event_error_code(&error).to_owned())?;
                let next = page.next().clone();
                let caught_up = page.next() == page.captured_head();
                if let Some(execution) = control.execution.clone() {
                    let signal = events.iter().any(|event| {
                        event.kind == "turn.ended"
                            || matches!(
                                event.status,
                                Some(
                                    "cancelled" | "not_resumed" | "settled" | "settlement_updated"
                                )
                            )
                    });
                    if looks.due(signal) {
                        match control
                            .step(service.thread_turn_end(target, caller, &execution))
                            .await
                        {
                            Ok(ThreadTurn::Ended(outcome, reply)) => {
                                return Ok(answered(
                                    target,
                                    &events,
                                    &next,
                                    !caught_up,
                                    turn_value(&execution, (outcome, reply)),
                                ))
                            }
                            Ok(ThreadTurn::Unfinished) => {
                                control.unreadable = false;
                                looks.missed(signal, true)
                            }
                            Ok(ThreadTurn::Unreadable) => {
                                control.unreadable = true;
                                looks.missed(signal, false)
                            }
                            Err(ended) => return control.finish(target, ended),
                        }
                    }
                    if caught_up {
                        control.idle(next);
                    } else {
                        control.read_to(next);
                    }
                    continue;
                }
                // A page of events this projection keeps out (message text,
                // thinking) is read past, never answered as an empty page.
                if events.is_empty() {
                    if !caught_up {
                        control.read_to(next);
                        continue;
                    }
                    control.idle(next);
                    if control.waited_out() {
                        return control.finish(target, SubscriptionEnd::Deadline);
                    }
                    continue;
                }
                // One ended turn per answer, with its reply; the rest follows
                // after its cursor.
                let Some(end) = events.iter().position(|event| event.kind == "turn.ended") else {
                    return Ok(
                        json!({"threadId":target.to_string(),"events":events,"cursor":next.encode(),"more":!caught_up,"timedOut":false}),
                    );
                };
                let more = end + 1 < events.len() || !caught_up;
                events.truncate(end + 1);
                let ended = &events[end];
                let execution = ended.execution_id.clone().unwrap_or_default();
                // Bounded on its own, as final authorization is: the page
                // is read, so a deadline here is no idle checkpoint.
                let reply = match control
                    .step_until(
                        service.thread_turn_end(target, caller, &execution),
                        clock::now() + SUBSCRIPTION_SETUP_TIMEOUT,
                    )
                    .await
                {
                    Ok(found) => found,
                    Err(SubscriptionEnd::Cancelled) => return Err("cancelled".into()),
                    Err(SubscriptionEnd::Deadline) => {
                        return Err(code(ConversationError::Unavailable))
                    }
                };
                // An ended turn whose history cannot be read now, or that is
                // still settling, is not a turn without a reply: the caller
                // asks again from its cursor.
                let ThreadTurn::Ended(outcome, reply) = reply else {
                    return Err(code(ConversationError::Unavailable));
                };
                let turn = turn_value(&execution, (outcome, reply));
                return Ok(
                    json!({"threadId":target.to_string(),"events":events,"cursor":ended.cursor,"more":more,"timedOut":false,"turn":turn}),
                );
            }
            EventRead::Idle(cursor) => {
                validate_event_cursor(target, &cursor)
                    .map_err(|error| event_error_code(&error).to_owned())?;
                if let Some(execution) = control.execution.clone() {
                    if looks.due(false) {
                        match control
                            .step(service.thread_turn_end(target, caller, &execution))
                            .await
                        {
                            Ok(ThreadTurn::Ended(outcome, reply)) => {
                                return Ok(answered(
                                    target,
                                    &[],
                                    &cursor,
                                    false,
                                    turn_value(&execution, (outcome, reply)),
                                ))
                            }
                            Ok(ThreadTurn::Unfinished) => {
                                control.unreadable = false;
                                looks.missed(false, true)
                            }
                            Ok(ThreadTurn::Unreadable) => {
                                control.unreadable = true;
                                looks.missed(false, false)
                            }
                            Err(ended) => return control.finish(target, ended),
                        }
                    }
                }
                control.idle(cursor);
                if control.waited_out() {
                    return control.finish(target, SubscriptionEnd::Deadline);
                }
                if let Err(ended) = control.step(clock::sleep(Duration::from_millis(250))).await {
                    return control.finish(target, ended);
                }
            }
        }
    }
}

/// When a call naming a turn looks in the thread's history for its end: at
/// once, again whenever a page shows a turn ending or settling, and again
/// every `LOOK_RETRY` while the history cannot be read, or while an end the
/// call saw is still settling.
#[derive(Default)]
struct TurnLooks {
    looked: bool,
    end_seen: bool,
    retry_at: Option<Instant>,
}

const LOOK_RETRY: Duration = Duration::from_secs(1);

impl TurnLooks {
    fn due(&self, signal: bool) -> bool {
        !self.looked || signal || self.retry_at.is_some_and(|at| clock::now() >= at)
    }

    /// A look did not find the end: `readable` says whether the history
    /// could be read at all.
    fn missed(&mut self, signal: bool, readable: bool) {
        self.looked = true;
        self.end_seen |= signal;
        self.retry_at = (!readable || self.end_seen).then(|| clock::now() + LOOK_RETRY);
    }
}

fn answered(
    target: &ConversationId,
    events: &[ThreadEvent],
    cursor: &CommittedEventCursor,
    more: bool,
    turn: Value,
) -> Value {
    json!({"threadId":target.to_string(),"events":events,"cursor":cursor.encode(),"more":more,"timedOut":false,"turn":turn})
}

/// An ended turn as an agent reads it: its outcome and final reply, cut so
/// the reply as written in the answer's JSON fits `MAX_REPLY_BYTES`.
fn turn_value(execution: &str, (outcome, reply): (&'static str, Option<String>)) -> Value {
    let written = |text: &str| serde_json::to_string(text).map_or(usize::MAX, |json| json.len());
    let (reply, cut) = match reply {
        Some(mut reply) if written(&reply) > MAX_REPLY_BYTES => {
            while written(&reply) + REPLY_CUT.len() > MAX_REPLY_BYTES {
                let over = written(&reply) + REPLY_CUT.len() - MAX_REPLY_BYTES;
                let mut end = reply.len().saturating_sub(over.max(1));
                while !reply.is_char_boundary(end) {
                    end -= 1;
                }
                reply.truncate(end);
            }
            reply.push_str(REPLY_CUT);
            (Some(reply), true)
        }
        reply => (reply, false),
    };
    json!({"executionId":execution,"finished":true,"outcome":outcome,"reply":reply,"replyCut":cut})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_five_browser_tools_are_listed() {
        let server = ConversationTools::new(std::sync::Arc::new(
            nessa_types::agents::AgentRegistry::compiled(),
        ));
        let tools = server.tools();
        let names: Vec<&str> = tools
            .iter()
            .filter_map(|tool| tool["name"].as_str())
            .collect();
        for name in [
            "browser_navigate",
            "browser_act",
            "browser_tabs",
            "browser_read",
            "browser_screenshot",
        ] {
            assert!(names.contains(&name), "{name}");
        }
        for tool in server.tools() {
            let Some(name) = tool["name"].as_str() else {
                continue;
            };
            if matches!(name, "browser_tabs" | "browser_read" | "browser_screenshot") {
                assert_eq!(tool["annotations"]["readOnlyHint"], true);
            }
            if name.starts_with("browser_") {
                assert_eq!(tool["inputSchema"]["additionalProperties"], false);
            }
        }
    }

    use nessa_conversation::application::Device;
    use nessa_session_view::view::{
        AskEffort, AskUndo, OwnerAsk, MAX_ASK_BACKGROUND_BYTES, MAX_ASK_CHOICE_DETAIL_BYTES,
        MAX_ASK_DETAIL_BYTES, MAX_ASK_LABEL_BYTES, MAX_ASK_STEPS, MAX_ASK_STEP_BYTES,
    };
    use serde_json::Map;

    #[test]
    fn a_directory_read_or_list_of_any_supported_size_comes_back_in_pages_that_fit() {
        for text in [
            "a".repeat(40 * 1024),
            "\\".repeat(MAX_ANSWER_BYTES),
            "é\u{1}".repeat(20_000),
            String::new(),
        ] {
            let (mut offset, mut read, mut pages) = (0, String::new(), 0);
            loop {
                let page = read_page(&text, offset).expect("page");
                assert!(fits(&page), "every page fits one answer");
                assert_eq!(page["bytes"], text.len());
                read.push_str(page["content"].as_str().unwrap());
                pages += 1;
                match page["next"].as_u64() {
                    Some(next) => offset = next as usize,
                    None => break,
                }
            }
            assert_eq!(read, text, "the pages make the whole file");
            assert!(pages <= text.len() / 1024 + 1);
        }
        assert_eq!(read_page("é", 1).unwrap_err(), "bad_offset");
        assert_eq!(read_page("é", 3).unwrap_err(), "bad_offset");

        let entries: Vec<nessa_conversation::application::DirectoryEntry> = (0..1000)
            .map(|index| nessa_conversation::application::DirectoryEntry {
                name: format!("{index:04}-{}", "\"".repeat(60)),
                directory: false,
                file: true,
            })
            .collect();
        let (mut after, mut listed) = (None::<String>, Vec::new());
        loop {
            let page = listed_page(&entries, after.as_deref());
            assert!(fits(&page), "every page fits one answer");
            for entry in page["entries"].as_array().unwrap() {
                listed.push(entry["name"].as_str().unwrap().to_owned());
            }
            match page["after"].as_str() {
                Some(next) => after = Some(next.to_owned()),
                None => break,
            }
        }
        let names: Vec<String> = entries.iter().map(|entry| entry.name.clone()).collect();
        assert_eq!(listed, names, "the pages list every entry once, in order");
    }

    #[test]
    fn past_the_thread_limit_the_agent_is_told_to_wait_in_its_own_turn() {
        let server = ConversationTools::new(std::sync::Arc::new(
            nessa_types::agents::AgentRegistry::compiled(),
        ));
        let tools = server.tools();
        let description = |name: &str| {
            tools
                .iter()
                .find(|tool| tool["name"] == name)
                .and_then(|tool| tool["description"].as_str())
                .unwrap_or_else(|| panic!("{name}"))
                .to_owned()
        };
        let catalog = server.skills().expect("skills");
        let workflows = catalog
            .list_resources()
            .into_iter()
            .find(|resource| resource.0.ends_with("references/workflows.md"))
            .and_then(|resource| catalog.read_resource(resource.0))
            .map(|(_, _, bytes)| String::from_utf8(bytes.to_vec()).expect("utf-8"))
            .expect("workflows.md");
        let create = description("create_thread");
        let send = description("send_message");
        let subscribe = description("subscribe");
        for text in [&create, THREAD_LIMIT, &workflows] {
            assert!(text.contains("not yet given work"), "{text}");
            assert!(text.contains("executionId"), "{text}");
            assert!(text.contains("close"), "{text}");
        }
        for text in [&create, THREAD_LIMIT, &workflows, &send, &subscribe] {
            assert!(text.contains("turn a report starts"), "{text}");
            assert!(!text.contains("wakes you to create"), "{text}");
        }
        assert!(workflows.contains("In the chat that leads a project it can also `send_message`"));
    }

    #[test]
    fn the_largest_directory_write_fits_one_built_in_message() {
        let tools = ConversationTools::new(std::sync::Arc::new(
            nessa_types::agents::AgentRegistry::compiled(),
        ))
        .tools();
        let write = tools
            .iter()
            .find(|tool| tool["name"] == "directory_write")
            .expect("directory_write");
        let longest = |field: &str| {
            let length = write["inputSchema"]["properties"][field]["maxLength"]
                .as_u64()
                .expect("maxLength") as usize;
            "\\ud83d\\ude00".repeat(length)
        };
        let line = format!(
            r#"{{"jsonrpc":"2.0","id":"{id}","method":"tools/call","params":{{"name":"directory_write","arguments":{{"path":"{path}","content":"{content}"}},"_meta":{{"progressToken":"{id}"}}}}}}"#,
            id = "i".repeat(256),
            path = longest("path"),
            content = longest("content"),
        );
        let parsed: Value = serde_json::from_str(&line).expect("one JSON message");
        assert_eq!(
            parsed["params"]["arguments"]["content"]
                .as_str()
                .unwrap()
                .chars()
                .count(),
            MAX_DIRECTORY_WRITE_BYTES
        );
        assert!(
            line.len() < nessa_mcp_servers::application::MAX_BUILT_IN_LINE_BYTES,
            "a write its schema admits ends the connection"
        );
    }

    #[test]
    fn a_read_turn_answer_cuts_context_first_and_keeps_the_start_whole() {
        let thread = ConversationId::new("00000000-0000-4000-8000-000000000001").expect("id");
        let reading = |execution: &str, origin: TurnOrigin, said: String| TurnReading {
            thread: thread.clone(),
            execution: execution.into(),
            origin,
            said,
        };
        // Quotes double in JSON and control characters take six bytes: four
        // earlier messages and eight relays of them overflow the answer alone.
        let mut turns: Vec<TurnReading> = (0..7)
            .map(|hop| {
                reading(
                    &format!("relay-{hop}"),
                    TurnOrigin::Agent {
                        thread: "00000000-0000-4000-8000-000000000001".into(),
                        execution: format!("relay-{}", hop + 1),
                    },
                    "\u{1}".repeat(4 * 1024),
                )
            })
            .collect();
        turns.push(reading(
            "start",
            TurnOrigin::Person {
                device: Device::Phone,
            },
            "close it".into(),
        ));
        let chain = TurnChain {
            turns,
            end: ChainEnd::Start,
            earlier: (0..4)
                .map(|at| {
                    reading(
                        &format!("earlier-{at}"),
                        TurnOrigin::Person {
                            device: Device::Computer,
                        },
                        "\"".repeat(8 * 1024),
                    )
                })
                .collect(),
        };
        let answer = turn_chain(&chain);
        assert!(fits(&answer), "the answer fits");
        let turns = answer["turns"].as_array().expect("turns");
        assert_eq!(turns.len(), 8, "every turn is listed");
        let start = turns.last().expect("start");
        assert_eq!(start["said"], "close it", "the start's words are whole");
        assert!(start.get("saidCut").is_none());
        assert_eq!(answer["startedBy"], "person");
        let earlier = answer["earlier"].as_array().expect("earlier");
        assert_eq!(earlier.len(), 4, "every earlier message is still named");
        assert!(earlier.iter().all(|entry| entry["saidCut"] == true));
    }

    #[tokio::test(start_paused = true)]
    async fn an_end_not_yet_readable_is_looked_for_again_until_it_is() {
        let mut looks = TurnLooks::default();
        assert!(looks.due(false), "the first look is at once");
        looks.missed(false, true);
        assert!(!looks.due(false), "a turn still running waits for a sign");
        tokio::time::advance(LOOK_RETRY * 3).await;
        assert!(!looks.due(false), "and only for a sign");
        assert!(looks.due(true));
        looks.missed(true, true);
        assert!(!looks.due(false), "a settling end is not hammered");
        tokio::time::advance(LOOK_RETRY).await;
        assert!(looks.due(false), "but looked for again with no new sign");
        looks.missed(false, true);
        tokio::time::advance(LOOK_RETRY).await;
        assert!(looks.due(false), "until it has settled");

        // A turn that ended before the call, whose history could not be read
        // at the first look, is looked for again with no sign at all.
        let mut looks = TurnLooks::default();
        looks.missed(false, false);
        assert!(!looks.due(false));
        tokio::time::advance(LOOK_RETRY).await;
        assert!(looks.due(false), "an unreadable history is asked again");
        looks.missed(false, true);
        tokio::time::advance(LOOK_RETRY * 3).await;
        assert!(
            !looks.due(false),
            "once readable and running, it waits for a sign"
        );
    }

    #[test]
    fn a_deadline_after_an_unreadable_look_is_unavailable_not_unfinished() {
        let (_stop, stop) = watch::channel(false);
        let target = thread("00000000-0000-4000-8000-000000000001").unwrap();
        let mut control = SubscriptionControl::new(stop, 1_000, Some("run".into()));
        control.idle(CommittedEventCursor::new(
            SessionId::new(target.to_string()).unwrap(),
            nessa_agent_ports::agent_execution::sessions::StreamIncarnation::new("incarnation")
                .unwrap(),
            0,
            None,
        ));
        control.unreadable = true;
        assert_eq!(
            control.finish(&target, SubscriptionEnd::Deadline),
            Err(code(ConversationError::Unavailable))
        );
        control.unreadable = false;
        let answer = control.finish(&target, SubscriptionEnd::Deadline).unwrap();
        assert_eq!(answer["turn"]["finished"], false);
    }

    #[test]
    fn a_long_reply_is_cut_so_it_fits_as_written_in_the_answer() {
        for reply in [
            "x".repeat(40_000),
            "\n".repeat(40_000),
            "é\"".repeat(20_000),
        ] {
            let turn = turn_value("run", ("completed", Some(reply.clone())));
            let carried = turn["reply"].as_str().unwrap();
            assert!(
                serde_json::to_string(carried).unwrap().len()
                    <= MAX_REPLY_BYTES + REPLY_CUT.len() * 2
            );
            assert!(carried.ends_with(REPLY_CUT));
            assert_eq!(turn["replyCut"], true);
            assert!(answer(json!({"turn": turn}))["isError"] == false);
        }
        let short = turn_value("run", ("completed", Some("hi".into())));
        assert_eq!(short["reply"], "hi");
        assert_eq!(short["replyCut"], false);
    }

    #[test]
    fn published_tool_arguments_preserve_omission_and_reject_null_and_unpublished_values() {
        fn decode(tool: &str, arguments: Value) -> Result<(), String> {
            match tool {
                "create_thread" => parse::<Create>(arguments)?.access().map(|_| ()),
                "send_message" => parse::<Send>(arguments).map(|_| ()),
                "stop_thread" => parse::<Stop>(arguments).map(|_| ()),
                "subscribe" => parse::<Follow>(arguments).map(|_| ()),
                "read_window" | "project_rules" => parse::<Window>(arguments).map(|_| ()),
                "arrange_window" => parse::<Arrange>(arguments).map(|_| ()),
                "show_panel_tab" => parse::<PanelTab>(arguments).map(|_| ()),
                "open_thread" => parse::<OpenThread>(arguments).map(|_| ()),
                "focus_pane" | "close_pane" => parse::<Pane>(arguments).map(|_| ()),
                "close_thread" => parse::<Close>(arguments).map(|_| ()),
                "read_turn" => parse::<ReadTurn>(arguments).map(|_| ()),
                "ask_owner" => parse::<Ask>(arguments).map(|_| ()),
                "decision_screen" => parse::<decision_helper_tools::Screen>(arguments).map(|_| ()),
                "helper_read_project_context" => {
                    parse::<decision_helper_tools::ReadContext>(arguments).map(|_| ())
                }
                "helper_read_chat" => {
                    parse::<decision_helper_tools::ReadChat>(arguments).map(|_| ())
                }
                "helper_list_project_artifacts" => {
                    parse::<decision_helper_tools::ListArtifacts>(arguments).map(|_| ())
                }
                "helper_read_project_artifact" => {
                    parse::<decision_helper_tools::ReadArtifact>(arguments).map(|_| ())
                }
                "helper_notes_edit" => {
                    parse::<decision_helper_tools::EditNotes>(arguments).map(|_| ())
                }
                "helper_propose_rule" => {
                    parse::<decision_helper_tools::ProposeRule>(arguments).map(|_| ())
                }
                "request_access" => parse::<RequestAccess>(arguments)?.kept().map(|_| ()),
                "read_changes" => {
                    parse::<super::super::change_tools::ReadChanges>(arguments).map(|_| ())
                }
                "set_change_guide" => {
                    parse::<super::super::change_tools::SetGuide>(arguments).map(|_| ())
                }
                "linked_folder" => {
                    parse::<super::super::linked_folder_tool::UseFolder>(arguments).map(|_| ())
                }
                "publish_page" => {
                    parse::<super::super::page_tools::PublishPage>(arguments).map(|_| ())
                }
                "publish_file" => parse::<Publish>(arguments).map(|_| ()),
                "edit_artifact" => {
                    parse::<super::super::artifact_tools::EditArtifact>(arguments).map(|_| ())
                }
                "read_artifact" => {
                    parse::<super::super::artifact_tools::ReadArtifact>(arguments).map(|_| ())
                }
                "list_artifacts" => {
                    parse::<super::super::artifact_tools::ListArtifacts>(arguments).map(|_| ())
                }
                "list_artifact_comments" => {
                    parse::<super::super::artifact_tools::ListComments>(arguments).map(|_| ())
                }
                "reply_to_artifact_comment" => {
                    parse::<super::super::artifact_tools::ReplyToComment>(arguments).map(|_| ())
                }
                "whoami" | "read_transcript" | "search_transcript" | "read_attachment" => {
                    let source = thread("00000000-0000-4000-8000-000000000001")?;
                    let mut arguments = arguments;
                    super::super::transcript_tools::thread_named(tool, &mut arguments)?;
                    super::super::transcript_tools::parse_args(tool, &source, arguments).map(|_| ())
                }
                "browser_navigate" => {
                    parse::<super::super::browser_tools::NavigateArgs>(arguments).map(|_| ())
                }
                "browser_act" => {
                    parse::<super::super::browser_tools::ActArgs>(arguments).map(|_| ())
                }
                "browser_tabs" => {
                    parse::<super::super::browser_tools::TabsArgs>(arguments).map(|_| ())
                }
                "browser_read" => {
                    parse::<super::super::browser_tools::ReadArgs>(arguments).map(|_| ())
                }
                "browser_screenshot" => {
                    parse::<super::super::browser_tools::ScreenshotArgs>(arguments).map(|_| ())
                }
                "directory_list" => parse::<DirectoryPath>(arguments).map(|_| ()),
                "directory_read" => parse::<DirectoryFile>(arguments).map(|_| ()),
                "directory_write" => parse::<DirectoryWrite>(arguments).map(|_| ()),
                "update_plan" => super::super::plan_tool::checked(arguments).map(|_| ()),
                "post_message" => super::super::post_tool::checked(arguments).map(|_| ()),
                "list_threads" => super::super::project_tools::checked(arguments).map(|_| ()),
                _ => panic!("uncovered published tool: {tool}"),
            }
        }
        fn example(shape: &Value) -> Value {
            if let Some(value) = shape["enum"].as_array().and_then(|values| values.first()) {
                return value.clone();
            }
            match shape["type"].as_str() {
                Some("string") => json!("valid"),
                Some("boolean") => json!(true),
                Some("integer") => shape.get("minimum").cloned().unwrap_or(json!(0)),
                Some("array") => Value::Array(
                    (0..shape["minItems"].as_u64().unwrap_or(1))
                        .map(|_| example(&shape["items"]))
                        .collect(),
                ),
                Some("object") => Value::Object(
                    shape["required"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|field| {
                            let field = field.as_str().unwrap();
                            (field.to_owned(), example(&shape["properties"][field]))
                        })
                        .collect(),
                ),
                _ => panic!("uncovered published scalar: {shape}"),
            }
        }
        for tool in ConversationTools::new(std::sync::Arc::new(
            nessa_types::agents::AgentRegistry::compiled(),
        ))
        .tools()
        {
            let name = tool["name"].as_str().unwrap();
            let schema = &tool["inputSchema"];
            let properties = schema["properties"].as_object().unwrap();
            let required = schema["required"].as_array().cloned().unwrap_or_default();
            let mut base = Map::new();
            for field in &required {
                let field = field.as_str().unwrap();
                base.insert(field.into(), example(&properties[field]));
            }
            assert!(decode(name, Value::Object(base.clone())).is_ok(), "{name}");
            let positional = Value::Array(base.values().cloned().collect());
            for shape in [positional, Value::Null, json!("arguments")] {
                assert_eq!(
                    decode(name, shape.clone()),
                    Err("invalid_request".into()),
                    "non-object {name}: {shape}"
                );
            }
            for (field, shape) in properties {
                let mut arguments = base.clone();
                arguments.insert(field.clone(), example(shape));
                assert!(
                    decode(name, Value::Object(arguments.clone())).is_ok(),
                    "valid {name}.{field}"
                );
                // Serde's map form of a valid value, e.g. {"steering": null}.
                let valid = example(shape);
                let key = valid
                    .as_str()
                    .map_or_else(|| valid.to_string(), str::to_owned);
                arguments.insert(field.clone(), json!({ key: null }));
                assert_eq!(
                    decode(name, Value::Object(arguments.clone())),
                    Err("invalid_request".into()),
                    "object-shaped {name}.{field}"
                );
                if shape.get("enum").is_some() {
                    arguments.insert(field.clone(), json!("Not A Published Value"));
                    assert_eq!(
                        decode(name, Value::Object(arguments.clone())),
                        Err("invalid_request".into()),
                        "unpublished {name}.{field}"
                    );
                }
                arguments.insert(field.clone(), Value::Null);
                assert_eq!(
                    decode(name, Value::Object(arguments.clone())),
                    Err("invalid_request".into()),
                    "null {name}.{field}"
                );
                arguments.remove(field);
                assert_eq!(
                    decode(name, Value::Object(arguments)).is_ok(),
                    !required.iter().any(|value| value.as_str() == Some(field)),
                    "omitted {name}.{field}"
                );
            }
        }
    }

    #[test]
    fn default_command_ids_are_stable_and_separate_source_operation_and_request() {
        let a = thread("00000000-0000-4000-8000-000000000001").unwrap();
        let b = thread("00000000-0000-4000-8000-000000000002").unwrap();
        assert_eq!(
            identity(&a, "request", "thread"),
            identity(&a, "request", "thread")
        );
        assert_ne!(
            identity(&a, "request", "thread"),
            identity(&b, "request", "thread")
        );
        assert_ne!(
            identity(&a, "request", "thread"),
            identity(&a, "request", "execution")
        );
        assert_ne!(
            identity(&a, "request", "thread"),
            identity(&a, "another", "thread")
        );
    }

    /// An ask is one short question, two to four distinct one-line choices
    /// and a recommendation with why; anything else is refused with a code
    /// that says what to shorten, before it is admitted.
    #[test]
    fn an_ask_is_short_or_refused_with_what_to_fix() {
        let ask = |question: &str, labels: &[&str], recommended: u8, reason: &str| {
            parse::<Ask>(json!({
                "question": question,
                "choices": labels
                    .iter()
                    .map(|label| json!({"label": label, "consequence": "Then that happens."}))
                    .collect::<Vec<_>>(),
                "recommended": recommended,
                "reason": reason,
            }))
            .unwrap()
            .kept()
        };
        let kept = ask(
            "  Ship the fix to Safari today?  ",
            &["Ship", "Wait"],
            0,
            "It passed.",
        )
        .unwrap();
        assert_eq!(kept.question, "Ship the fix to Safari today?");
        assert_eq!(kept.ask_id.len(), 32);
        let words = "word ".repeat(MAX_ASK_QUESTION_WORDS + 1);
        let refused = |result: Result<OwnerAsk, String>| result.unwrap_err();
        assert_eq!(
            refused(ask(&words, &["A", "B"], 0, "r")),
            "ask_question_too_long"
        );
        assert_eq!(
            refused(ask("", &["A", "B"], 0, "r")),
            "ask_question_too_long"
        );
        assert_eq!(refused(ask("Which?", &["A"], 0, "r")), "ask_choices");
        assert_eq!(
            refused(ask("Which?", &["A", "B", "C", "D", "E"], 0, "r")),
            "ask_choices"
        );
        assert_eq!(
            refused(ask("Which?", &["Same", "same"], 0, "r")),
            "ask_choices"
        );
        assert_eq!(
            refused(ask("Which?", &["A", "B"], 2, "r")),
            "ask_recommended"
        );
        assert_eq!(
            refused(ask("Which?", &["A", "B"], 0, &"long ".repeat(50))),
            "ask_line_too_long"
        );
        assert_eq!(
            refused(ask(
                "Which?",
                &[&"x".repeat(MAX_ASK_LABEL_BYTES + 1), "B"],
                0,
                "r"
            )),
            "ask_line_too_long"
        );
        assert_eq!(
            refused(ask("Which\nnow?", &["A", "B"], 0, "r")),
            "ask_not_one_line"
        );
    }

    #[test]
    fn spec_dset_008_an_ask_lists_up_to_four_assumptions_with_their_basis() {
        use nessa_session_view::view::{AskAssumption, AssumptionBasis, MAX_ASK_ASSUMPTIONS};
        let ask = |assumptions: serde_json::Value| {
            let input = json!({
                "question": "Which cap?",
                "choices": [
                    {"label": "Cap at 4", "consequence": "Panes stop at four."},
                    {"label": "No cap", "consequence": "Panes split forever."},
                ],
                "recommended": 0,
                "reason": "Four fits a laptop.",
                "assumptions": assumptions,
            });
            parse::<Ask>(input).map_err(|_| "parse".to_owned())?.kept()
        };
        let kept = ask(json!([
            {"text": " Windows are laptop sized. ", "basis": "guess"},
            {"text": "The pane store caps nothing today.", "basis": "fact"},
        ]))
        .unwrap();
        assert_eq!(
            kept.assumptions,
            [
                AskAssumption {
                    text: "Windows are laptop sized.".into(),
                    basis: AssumptionBasis::Guess,
                },
                AskAssumption {
                    text: "The pane store caps nothing today.".into(),
                    basis: AssumptionBasis::Fact,
                },
            ]
        );
        let one = json!({"text": "a", "basis": "guess"});
        assert_eq!(
            ask(json!(vec![one.clone(); MAX_ASK_ASSUMPTIONS]))
                .unwrap()
                .assumptions
                .len(),
            MAX_ASK_ASSUMPTIONS
        );
        for refused in [
            json!(vec![one; MAX_ASK_ASSUMPTIONS + 1]),
            json!([{"text": "x".repeat(MAX_ASK_LINE_BYTES + 1), "basis": "guess"}]),
            json!([{"text": " ", "basis": "fact"}]),
        ] {
            assert_eq!(ask(refused).unwrap_err(), "ask_details");
        }
        assert_eq!(
            ask(json!([{"text": "one\ntwo", "basis": "guess"}])).unwrap_err(),
            "ask_not_one_line"
        );
        assert_eq!(
            ask(json!([{"text": "a", "basis": "rule"}])).unwrap_err(),
            "invalid_request"
        );
        assert_eq!(
            ask(json!([{"text": "a", "basis": "rule", "rule": {"id": "r-1", "rev": 2}}]))
                .unwrap()
                .assumptions,
            [AskAssumption {
                text: "a".into(),
                basis: AssumptionBasis::Rule {
                    id: "r-1".into(),
                    rev: 2,
                },
            }]
        );
        assert_eq!(
            ask(json!([{"text": "a", "basis": "hunch"}])).unwrap_err(),
            "parse"
        );
    }

    /// An ask may say more: a summary, and per choice its undo, effort,
    /// pros and cons. Each is bounded like the rest, and an auto-pick is
    /// allowed only when the recommended choice is easy to undo.
    #[test]
    fn an_ask_may_say_more_within_bounds() {
        let ask = |extra: serde_json::Value, choice: serde_json::Value| {
            let mut input = json!({
                "question": "Which cap?",
                "choices": [
                    {"label": "Cap at 4", "consequence": "Panes stop at four."},
                    {"label": "No cap", "consequence": "Panes split forever."},
                ],
                "recommended": 0,
                "reason": "Four fits a laptop.",
            });
            for (key, value) in extra.as_object().unwrap() {
                input[key] = value.clone();
            }
            for (key, value) in choice.as_object().unwrap() {
                input["choices"][0][key] = value.clone();
            }
            parse::<Ask>(input).map_err(|_| "parse".to_owned())?.kept()
        };
        let kept = ask(
            json!({"summary": " How many panes a window holds. ", "autoPick": "allowed"}),
            json!({"undo": "easy", "effort": "small", "pros": [" Fits "], "cons": ["Less room"]}),
        )
        .unwrap();
        assert_eq!(
            kept.summary.as_deref(),
            Some("How many panes a window holds.")
        );
        assert_eq!(kept.choices[0].pros, ["Fits"]);
        assert_eq!(kept.choices[0].undo, Some(AskUndo::Easy));
        assert_eq!(kept.choices[0].effort, Some(AskEffort::Small));
        assert_eq!(
            kept.auto_pick,
            Some(nessa_session_view::view::AutoPick::Allowed)
        );

        let plain = ask(json!({}), json!({})).unwrap();
        assert_eq!(plain.auto_pick, None);
        assert_eq!(
            ask(json!({"autoPick": "never"}), json!({"undo": "easy"}))
                .unwrap()
                .auto_pick,
            Some(nessa_session_view::view::AutoPick::Never)
        );

        let folder = ask(json!({}), json!({"undo": "easy", "picks": "folder"})).unwrap();
        assert_eq!(
            folder.choices[0].picks,
            Some(nessa_session_view::view::AskPick::Folder)
        );
        assert_eq!(folder.choices[1].picks, None);
        assert_eq!(
            ask(json!({}), json!({"picks": "file"})).unwrap_err(),
            "parse"
        );
        assert_eq!(
            ask(
                json!({"autoPick": "allowed"}),
                json!({"undo": "easy", "picks": "folder"})
            )
            .unwrap_err(),
            "ask_auto_pick"
        );

        for undo in [json!({}), json!({"undo": "costly"}), json!({"undo": "no"})] {
            assert_eq!(
                ask(json!({"autoPick": "allowed"}), undo).unwrap_err(),
                "ask_auto_pick"
            );
        }
        let long = "x".repeat(MAX_ASK_DETAIL_BYTES + 1);
        for (extra, choice) in [
            (json!({"summary": ""}), json!({})),
            (
                json!({"summary": "y".repeat(MAX_ASK_LINE_BYTES + 1)}),
                json!({}),
            ),
            (json!({}), json!({"pros": ["a", "b", "c"]})),
            (json!({}), json!({"cons": [long]})),
            (json!({}), json!({"cons": [" "]})),
        ] {
            assert_eq!(ask(extra, choice).unwrap_err(), "ask_details");
        }
        assert_eq!(
            ask(json!({}), json!({"pros": ["one\ntwo"]})).unwrap_err(),
            "ask_not_one_line"
        );
        // A background may run over lines, as Markdown does; steps are one
        // line each. The whole ask still has to fit what the store keeps.
        let detailed = ask(
            json!({"background": " Found:\n\n- the flake\n", "steps": [" Ran it 120 times ", "Traced it"]}),
            json!({}),
        )
        .unwrap();
        assert_eq!(
            detailed.background.as_deref(),
            Some("Found:\n\n- the flake")
        );
        assert_eq!(detailed.steps, ["Ran it 120 times", "Traced it"]);
        assert_eq!(
            ask(json!({"steps": ["one\ntwo"]}), json!({})).unwrap_err(),
            "ask_not_one_line"
        );
        for extra in [
            json!({"background": " "}),
            json!({"background": "b".repeat(MAX_ASK_BACKGROUND_BYTES + 1)}),
            json!({"steps": vec!["s"; MAX_ASK_STEPS + 1]}),
            json!({"steps": ["s".repeat(MAX_ASK_STEP_BYTES + 1)]}),
            json!({"background": "\u{7}"}),
            // Each part within its own bound is checked by the loop; the whole
            // ask, escaped, is checked below.
        ] {
            assert_eq!(ask(extra, json!({})).unwrap_err(), "ask_details");
        }
        let explained = ask(
            json!({}),
            json!({"detail": " Why:\n\n```mermaid\nflowchart LR\n  a --> b\n```\n"}),
        )
        .unwrap();
        assert_eq!(
            explained.choices[0].detail.as_deref(),
            Some("Why:\n\n```mermaid\nflowchart LR\n  a --> b\n```")
        );
        assert_eq!(ask(json!({}), json!({})).unwrap().choices[0].detail, None);
        for choice in [
            json!({"detail": " "}),
            json!({"detail": "d".repeat(MAX_ASK_CHOICE_DETAIL_BYTES + 1)}),
            json!({"detail": "\u{7}"}),
        ] {
            assert_eq!(ask(json!({}), choice).unwrap_err(), "ask_details");
        }
        let quotes = |count: usize| "\"".repeat(count);
        let whole = ask(
            json!({
                "background": quotes(MAX_ASK_BACKGROUND_BYTES),
                "steps": vec![quotes(MAX_ASK_STEP_BYTES); MAX_ASK_STEPS],
            }),
            json!({
                "consequence": quotes(MAX_ASK_LINE_BYTES),
                "pros": [quotes(MAX_ASK_DETAIL_BYTES), quotes(MAX_ASK_DETAIL_BYTES)],
                "cons": [quotes(MAX_ASK_DETAIL_BYTES), quotes(MAX_ASK_DETAIL_BYTES)],
            }),
        );
        assert!(
            whole.as_ref().err().map(String::as_str) == Some("ask_details"),
            "every part within its bound, the whole escaped past what is kept"
        );
        assert_eq!(
            ask(json!({}), json!({"undo": "maybe"})).unwrap_err(),
            "parse"
        );
        assert_eq!(
            ask(json!({"summary": null}), json!({})).unwrap_err(),
            "parse"
        );
    }

    #[test]
    fn tool_schemas_and_parsing_expose_no_source_authority_or_permission_bypass() {
        let tools = ConversationTools::new(std::sync::Arc::new(
            nessa_types::agents::AgentRegistry::compiled(),
        ))
        .tools();
        assert_eq!(
            tools
                .iter()
                .map(|tool| tool["name"].as_str().unwrap())
                .collect::<Vec<_>>(),
            [
                "create_thread",
                "send_message",
                "subscribe",
                "stop_thread",
                "read_window",
                "arrange_window",
                "show_panel_tab",
                "open_thread",
                "focus_pane",
                "close_pane",
                "read_turn",
                "ask_owner",
                "project_rules",
                "decision_screen",
                "helper_read_project_context",
                "helper_read_chat",
                "helper_list_project_artifacts",
                "helper_read_project_artifact",
                "helper_notes_edit",
                "helper_propose_rule",
                "request_access",
                "publish_file",
                "directory_list",
                "directory_read",
                "directory_write",
                "close_thread",
                "update_plan",
                "post_message",
                "linked_folder",
                "list_threads",
                "read_changes",
                "set_change_guide",
                "list_artifacts",
                "read_artifact",
                "edit_artifact",
                "list_artifact_comments",
                "reply_to_artifact_comment",
                "publish_page",
                "whoami",
                "read_transcript",
                "search_transcript",
                "read_attachment",
                "browser_navigate",
                "browser_act",
                "browser_tabs",
                "browser_read",
                "browser_screenshot",
            ]
        );
        for tool in tools {
            assert_eq!(tool["inputSchema"]["additionalProperties"], false);
        }
        assert!(parse::<Create>(json!({"ownerId":"other"})).is_err());
        assert!(parse::<Create>(json!({"approvalMode":"full"})).is_err());
        assert!(
            parse::<Send>(json!({"threadId":"target","message":"hello","mode":"unknown"})).is_err()
        );
        assert_eq!(
            parse::<Send>(json!({"threadId":"target","message":"hello"}))
                .unwrap()
                .mode
                .name(),
            "queued"
        );
        assert!(parse::<Send>(
            json!({"threadId":"target","message":"hello","sourceExecutionId":"forged"})
        )
        .is_err());
        // close_thread names at most a thread; read_turn names exactly a turn.
        assert!(parse::<Close>(json!({"threadId":"child"}))
            .unwrap()
            .thread_id
            .is_some());
        assert!(parse::<Close>(json!({"threadId":null})).is_err());
        assert!(parse::<ReadTurn>(json!({"threadId":"t"})).is_err());
        assert!(
            parse::<ReadTurn>(json!({"threadId":"t","executionId":"e","origin":"person"})).is_err()
        );
    }

    #[test]
    fn oversized_tool_results_fail_before_text_and_structured_content_are_duplicated() {
        let value = answer(json!({"value":"x".repeat(32*1024)}));
        assert_eq!(value["isError"], true);
        assert_eq!(value["structuredContent"]["error"], "tool_result_too_large");
        assert_eq!(answer(json!({"value":"small"}))["isError"], false);
    }

    #[test]
    fn spec_apppane_006_read_window_names_an_apps_pane_by_app_and_view() {
        use nessa_types::app_identity::{AppViewId, ExtensionAppId};
        use nessa_workspace_windows::PublishedWindow;
        use nessa_workspace_windows::{
            AppViewRef, WindowArrangement, WindowColumn, WindowPane, WorkspaceWindow,
        };
        let app = AppViewRef::new(
            ExtensionAppId::new("notes").unwrap(),
            AppViewId::new("aside").unwrap(),
        );
        let window = WorkspaceWindow::new(
            WindowArrangement::Columns,
            true,
            true,
            WindowShowing::Panes,
            WindowPanel::new(false, vec![], None).unwrap(),
            vec![WindowColumn::new(
                100,
                vec![WindowPane::new(100, true, PaneContent::App(app)).unwrap()],
            )
            .unwrap()],
        )
        .unwrap();
        let reading = WindowReading {
            windows: vec![PublishedWindow {
                id: "7d9f2a4e-1b3c-4d5e-8f60-718293a4b5c6".into(),
                revision: 1,
                window: Arc::new(window),
            }],
            conversations: std::collections::HashMap::new(),
        };
        let me = ConversationId::new("0b3b8f0e-6f43-4a51-9d55-0e7e4f7f8a11").unwrap();
        let pane = &window_view(&me, &reading)["windows"][0]["panes"][0];
        assert_eq!(pane["kind"], "app");
        assert_eq!(pane["app"], json!({"id": "notes", "view": "aside"}));
        assert!(pane.get("title").is_none());
    }

    #[test]
    fn read_window_says_each_pane_in_words_and_where_the_caller_is() {
        use nessa_workspace_windows::PublishedWindow;
        use nessa_workspace_windows::{
            WidgetRef, WindowArrangement, WindowColumn, WindowPane, WorkspaceWindow,
        };
        let me = ConversationId::new("0b3b8f0e-6f43-4a51-9d55-0e7e4f7f8a11").unwrap();
        let other = ConversationId::new("1c4c9f1f-7054-4b62-8e66-1f8f5f8f9b22").unwrap();
        let hidden = ConversationId::new("2d5daf2f-8165-4c73-9f77-2f9f6f9fac33").unwrap();
        let window = WorkspaceWindow::new(
            WindowArrangement::Columns,
            false,
            true,
            WindowShowing::Panes,
            WindowPanel::new(false, vec![], None).unwrap(),
            vec![
                WindowColumn::new(
                    40,
                    vec![
                        WindowPane::new(100, false, PaneContent::Conversation(other.clone()))
                            .unwrap(),
                    ],
                )
                .unwrap(),
                WindowColumn::new(
                    60,
                    vec![
                        WindowPane::new(50, true, PaneContent::Conversation(me.clone())).unwrap(),
                        WindowPane::new(25, false, PaneContent::Conversation(hidden.clone()))
                            .unwrap(),
                        WindowPane::new(
                            25,
                            false,
                            PaneContent::Widget(
                                WidgetRef::new("files".into(), "readme".into()).unwrap(),
                            ),
                        )
                        .unwrap(),
                    ],
                )
                .unwrap(),
            ],
        )
        .unwrap();
        let reading = WindowReading {
            windows: vec![PublishedWindow {
                id: "7d9f2a4e-1b3c-4d5e-8f60-718293a4b5c6".into(),
                revision: 3,
                window: Arc::new(window),
            }],
            conversations: std::collections::HashMap::from([
                (
                    me.clone(),
                    PaneConversation::Shown {
                        title: Some("hi".into()),
                        agent: Some(AgentId::CLAUDE),
                        model: "claude-opus-5".into(),
                    },
                ),
                (
                    other.clone(),
                    PaneConversation::Shown {
                        title: Some("Hey".into()),
                        agent: Some(AgentId::CODEX),
                        model: "gpt-6-astra".into(),
                    },
                ),
                (hidden.clone(), PaneConversation::Unavailable),
            ]),
        };
        let view = window_view(&me, &reading);
        assert_eq!(
            view["you"],
            json!({"threadId": me.to_string(), "shown": true, "window": 1, "pane": 2,
                   "position": "top right", "focused": true, "covered": false})
        );
        let window = &view["windows"][0];
        assert_eq!(window["sidebar"], "closed");
        assert_eq!(window["sessionList"], "open");
        assert_eq!(window["showing"], "panes");
        assert_eq!(window["panel"]["open"], "closed");
        assert_eq!(window["panel"]["tabs"], json!([]));
        assert!(window["panel"].get("front").is_none());
        let panes = window["panes"].as_array().unwrap();
        assert_eq!(panes[0]["position"], "left");
        assert_eq!(panes[0]["title"], "Hey");
        assert_eq!(panes[0]["agent"], "codex");
        assert_eq!(panes[0]["you"], false);
        assert_eq!(panes[0]["widthPercent"], 40);
        assert_eq!(panes[1]["you"], true);
        assert_eq!(panes[2]["position"], "middle right");
        assert_eq!(panes[2]["available"], false);
        assert!(panes[2].get("title").is_none());
        assert_eq!(panes[3]["kind"], "widget");
        assert_eq!(
            panes[3]["widget"],
            json!({"plugin": "files", "id": "readme"})
        );

        let elsewhere = window_view(
            &ConversationId::new("3e6ebf3f-9276-4d84-8f88-3fafafafbd44").unwrap(),
            &reading,
        );
        assert_eq!(elsewhere["you"]["shown"], false);
    }

    #[test]
    fn read_window_says_the_focused_chats_panel() {
        use nessa_workspace_windows::PublishedWindow;
        use nessa_workspace_windows::{
            WidgetRef, WindowArrangement, WindowColumn, WindowPane, WorkspaceWindow,
        };
        let me = ConversationId::new("0b3b8f0e-6f43-4a51-9d55-0e7e4f7f8a11").unwrap();
        let other = ConversationId::new("1c4c9f1f-7054-4b62-8e66-1f8f5f8f9b22").unwrap();
        let tab = |plugin: &str, id: &str| WidgetRef::new(plugin.into(), id.into()).unwrap();
        let subagents = tab("subagents", "chat");
        let app = tab("mcp:huddle", "call-1");
        let notes = tab("subagents", "other");
        let reading_of = |focused: ConversationId,
                          open: bool,
                          tabs: Vec<WidgetRef>,
                          front: Option<WidgetRef>| {
            let window = WorkspaceWindow::new(
                WindowArrangement::Columns,
                true,
                false,
                WindowShowing::Panes,
                WindowPanel::new(open, tabs, front).unwrap(),
                vec![WindowColumn::new(
                    100,
                    vec![WindowPane::new(100, true, PaneContent::Conversation(focused)).unwrap()],
                )
                .unwrap()],
            )
            .unwrap();
            window_view(
                &me,
                &WindowReading {
                    windows: vec![PublishedWindow {
                        id: "7d9f2a4e-1b3c-4d5e-8f60-718293a4b5c6".into(),
                        revision: 1,
                        window: Arc::new(window),
                    }],
                    conversations: Default::default(),
                },
            )
        };
        let said = |view: Value| view["windows"][0]["panel"].clone();
        // Closed: the chat's tabs stay listed, and the front is named.
        let closed = said(reading_of(
            me.clone(),
            false,
            vec![subagents.clone(), app.clone()],
            Some(subagents.clone()),
        ));
        assert_eq!(closed["open"], "closed");
        assert_eq!(
            closed["tabs"],
            json!([
                {"plugin": "subagents", "id": "chat"},
                {"plugin": "mcp:huddle", "id": "call-1"}
            ])
        );
        assert_eq!(
            closed["front"],
            json!({"plugin": "subagents", "id": "chat"})
        );
        // Open with the same tabs.
        let open = said(reading_of(
            me.clone(),
            true,
            vec![subagents.clone(), app.clone()],
            Some(subagents.clone()),
        ));
        assert_eq!(open["open"], "open");
        assert_eq!(open["tabs"], closed["tabs"]);
        assert_eq!(open["front"], closed["front"]);
        // The other tab comes to the front. The order stays.
        let front = said(reading_of(
            me.clone(),
            true,
            vec![subagents.clone(), app.clone()],
            Some(app),
        ));
        assert_eq!(front["open"], "open");
        assert_eq!(front["tabs"], open["tabs"]);
        assert_eq!(
            front["front"],
            json!({"plugin": "mcp:huddle", "id": "call-1"})
        );
        // The other chat in front: its tabs. Open is the window's.
        let switched = said(reading_of(other, true, vec![notes.clone()], Some(notes)));
        assert_eq!(switched["open"], "open");
        assert_eq!(
            switched["tabs"],
            json!([{"plugin": "subagents", "id": "other"}])
        );
        assert_eq!(switched["front"]["id"], "other");
        // The last tab closed: the panel stays open and names no front.
        let empty = said(reading_of(me.clone(), true, vec![], None));
        assert_eq!(empty["open"], "open");
        assert_eq!(empty["tabs"], json!([]));
        assert!(empty.get("front").is_none());
    }

    #[test]
    fn read_window_names_the_focused_pane_says_what_is_covered_and_fits_one_result() {
        use nessa_workspace_windows::PublishedWindow;
        use nessa_workspace_windows::{
            WindowArrangement, WindowColumn, WindowPane, WorkspaceWindow,
        };
        let me = ConversationId::new("0b3b8f0e-6f43-4a51-9d55-0e7e4f7f8a11").unwrap();
        let shown = |showing, focused| {
            Arc::new(
                WorkspaceWindow::new(
                    WindowArrangement::Columns,
                    true,
                    true,
                    showing,
                    WindowPanel::new(false, vec![], None).unwrap(),
                    vec![WindowColumn::new(
                        100,
                        vec![
                            WindowPane::new(100, focused, PaneContent::Conversation(me.clone()))
                                .unwrap(),
                        ],
                    )
                    .unwrap()],
                )
                .unwrap(),
            )
        };
        let published = |window| PublishedWindow {
            id: "7d9f2a4e-1b3c-4d5e-8f60-718293a4b5c6".into(),
            revision: 1,
            window,
        };
        // Shown unfocused in the first window, focused under the overview in the second.
        let reading = WindowReading {
            windows: vec![
                published(shown(WindowShowing::Panes, false)),
                published(shown(WindowShowing::Agents, true)),
            ],
            conversations: Default::default(),
        };
        let view = window_view(&me, &reading);
        assert_eq!(view["you"]["window"], 2);
        assert_eq!(view["you"]["covered"], true);
        assert_eq!(view["windows"][1]["covered"], true);
        assert!(view.get("more").is_none());

        // More windows than one result holds: the rest are counted, and the
        // window showing the caller is kept.
        let other = ConversationId::new("1c4c9f1f-7054-4b62-8e66-1f8f5f8f9b22").unwrap();
        let full = |content: &dyn Fn() -> PaneContent| {
            published(Arc::new(
                WorkspaceWindow::new(
                    WindowArrangement::Columns,
                    true,
                    true,
                    WindowShowing::Panes,
                    WindowPanel::new(false, vec![], None).unwrap(),
                    (0..8)
                        .map(|_| {
                            WindowColumn::new(
                                12,
                                (0..8)
                                    .map(|_| WindowPane::new(12, false, content()).unwrap())
                                    .collect(),
                            )
                            .unwrap()
                        })
                        .collect(),
                )
                .unwrap(),
            ))
        };
        let mut windows: Vec<_> = (0..6)
            .map(|_| full(&|| PaneContent::Conversation(other.clone())))
            .collect();
        windows.push(full(&|| PaneContent::Conversation(me.clone())));
        let view = window_view(
            &me,
            &WindowReading {
                windows,
                conversations: Default::default(),
            },
        );
        let listed = view["windows"].as_array().unwrap();
        assert!(view["more"].as_u64().unwrap() > 0);
        assert_eq!(listed.len() + view["more"].as_u64().unwrap() as usize, 7);
        assert_eq!(view["you"]["window"], 7);
        assert!(listed.iter().any(|window| window["window"] == 7));
        assert_eq!(answer(view)["isError"], false);
    }

    #[tokio::test]
    async fn calls_before_service_attachment_fail_honestly() {
        let server = ConversationTools::new(std::sync::Arc::new(
            nessa_types::agents::AgentRegistry::compiled(),
        ));
        let (_, stop) = watch::channel(false);
        let value = server
            .call(
                &SessionId::new("source").unwrap(),
                "call".into(),
                "create_thread".into(),
                json!({}),
                stop,
            )
            .await
            .result;
        assert_eq!(value["isError"], true);
        assert_eq!(
            value["structuredContent"]["error"],
            "agent_tools_unavailable"
        );
    }
}

#[cfg(test)]
#[path = "../tests/mcp_servers/conversation_tools_subscription.rs"]
mod subscription_tests;
