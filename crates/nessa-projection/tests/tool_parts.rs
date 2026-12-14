//! One tool call is one part of its turn, however many updates it has (#418).
//!
//! A harness reports one call as an announcement and then updates under the
//! same `toolCallId`: Codex, in the recordings, as an announcement, a bare
//! status and a completion, or as an announcement and a completion (the
//! recorded `review_rows` turn, which has no permission request); Claude as
//! three to five frames. The desktop draws a card, and
//! for an app a mount, per part, so a part per update was a card per update.
//!
//! The recorded frames are the SDK's parser fixtures. Turning a frame into an
//! update is the SDK's (its wire tests show every frame of one call keeps that
//! call's id); what reaches the projection from a frame, and all this tests
//! needs, is that id and the status the frame states.
use super::tests::{committed_tool_view, completed_snapshot, event, projection};
use crate::projection::{bound_view, bound_view_within, Projection, MAX_VIEW_TOOLS};
#[allow(unused_imports)]
use crate::{IntoView, ViewOf};
use nessa_protocol::conversation::view::{ConversationView, MAX_TOOL_STEPS};
use nessa_sdk::application::agent_execution::executions::{ExecutionEvent, ExecutionUpdate};
use nessa_sdk::application::agent_execution::sessions::SessionSnapshot;
use nessa_sdk::domain::agent_execution::executions::{ExecutionId, MessageChunk, MessageId};
use nessa_sdk::domain::agent_execution::tools::{
    ToolCallId, ToolCallUpdate, ToolContent, ToolKind, ToolStatus,
};
use serde_json::Value;

const CODEX: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../nessa-sdk/tests/infrastructure/acp/vendors/codex/tools/fixtures/mcp_live_frames.json"
));
const CLAUDE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../nessa-sdk/tests/infrastructure/acp/vendors/claude/tools/fixtures/mcp_live_frames.json"
));

fn status(frame: &Value) -> Option<ToolStatus> {
    frame.get("status").map(|status| match status.as_str() {
        Some("pending") => ToolStatus::Pending,
        Some("in_progress") => ToolStatus::Running,
        Some("completed") => ToolStatus::Completed,
        Some("failed") => ToolStatus::Failed,
        _ => panic!("recorded status {status}"),
    })
}

fn update(id: &str, status: Option<ToolStatus>) -> ExecutionEvent {
    event(ExecutionUpdate::Tool(ToolCallUpdate::new(
        ToolCallId::new(id).unwrap(),
        None,
        None,
        status,
        None,
        None,
    )))
}

fn text(chunk: &str) -> ExecutionEvent {
    event(ExecutionUpdate::Message(MessageChunk::text(chunk)))
}

/// The turn's tool parts, as `(tool id, offset)` in order.
fn tool_parts(view: &ConversationView, turn: usize) -> Vec<(String, usize)> {
    view.messages[turn]
        .parts
        .iter()
        .filter(|part| part.kind == "tool")
        .map(|part| (part.tool_id.clone(), part.offset))
        .collect()
}

/// Every recorded call of one harness, a sentence of text after each, through
/// the projection: one part per call, at its announcement, and the call's
/// entry at the status its last frame stated.
fn one_part_per_recorded_call(recorded: &str) {
    let recorded: Value = serde_json::from_str(recorded).unwrap();
    let mut events = Vec::new();
    let mut expected = Vec::new();
    let mut last_status = Vec::new();
    for frames in recorded["calls"].as_object().unwrap().values() {
        let frames = frames.as_array().unwrap();
        let id = frames[0]["toolCallId"].as_str().unwrap();
        assert!(frames.len() >= 3, "{id}: a call of one frame tests nothing");
        expected.push((id.to_owned(), events.len()));
        for frame in frames {
            assert_eq!(frame["toolCallId"], id);
            events.push(update(id, status(frame)));
        }
        last_status.push(frames.iter().rev().find_map(status).unwrap());
        events.push(text("Done. "));
    }
    let view = committed_tool_view(&events);
    assert_eq!(tool_parts(&view, 0), expected);
    assert_eq!(view.tools.len(), expected.len());
    for ((id, _), status) in expected.iter().zip(last_status) {
        let tool = view.tools.iter().find(|tool| &tool.tool_id == id).unwrap();
        let shown = match status {
            ToolStatus::Completed => "completed",
            ToolStatus::Failed => "failed",
            other => panic!("a recorded call ended {other:?}"),
        };
        assert_eq!(tool.status, shown, "{id}");
    }
    // The text between the calls is all still there, in its own parts.
    let texts = view.messages[0]
        .parts
        .iter()
        .filter(|part| part.kind == "text")
        .count();
    assert_eq!(texts, expected.len());
    assert!(!view.truncated);
}

#[test]
fn each_recorded_codex_mcp_call_is_one_tool_part() {
    one_part_per_recorded_call(CODEX);
}

#[test]
fn each_recorded_claude_call_is_one_tool_part() {
    one_part_per_recorded_call(CLAUDE);
}

/// A call Codex ran without asking (#500), recorded in two frames with no bare
/// `in_progress` update between them: one part, at its announcement, its
/// entry completed.
#[test]
fn a_recorded_codex_call_run_without_asking_is_one_tool_part() {
    let recorded: Value = serde_json::from_str(CODEX).unwrap();
    let frames = recorded["toolSearchTurn"]["frames"].as_array().unwrap();
    assert_eq!(frames.len(), 2);
    let id = frames[0]["toolCallId"].as_str().unwrap();
    let mut events = Vec::new();
    for frame in frames {
        assert_eq!(frame["toolCallId"], id);
        events.push(update(id, status(frame)));
    }
    events.push(text("DONE"));
    let view = committed_tool_view(&events);
    assert_eq!(tool_parts(&view, 0), vec![(id.to_owned(), 0)]);
    assert_eq!(view.tools.len(), 1);
    assert_eq!(view.tools[0].status, "completed");
}

/// Row: a later update with only a status changes the call's entry, not the
/// turn's parts. The other way: a status-only update for a call not seen yet
/// is that call's first update, and gives it its part.
#[test]
fn a_bare_status_update_moves_the_status_and_adds_no_part() {
    let announced = vec![
        update("call", Some(ToolStatus::Running)),
        update("call", Some(ToolStatus::Running)),
    ];
    let shown = committed_tool_view(&announced);
    assert_eq!(tool_parts(&shown, 0), vec![("call".into(), 0)]);
    assert_eq!(shown.tools[0].status, "running");

    let mut first_of_another = announced;
    first_of_another.push(update("other", Some(ToolStatus::Running)));
    let shown = committed_tool_view(&first_of_another);
    assert_eq!(
        tool_parts(&shown, 0),
        vec![("call".into(), 0), ("other".into(), 2)]
    );
}

/// Row: the completion merges into the call's one entry — its result and
/// status replace what was there, a field it leaves out stays — and adds no
/// part. The part stays at the announcement's offset; the text streamed
/// around the completion is one part, as it reads.
#[test]
fn a_completion_merges_into_the_one_entry_at_the_announcements_place() {
    let id = ToolCallId::new("call").unwrap();
    let events = vec![
        event(ExecutionUpdate::Tool(ToolCallUpdate::new(
            id.clone(),
            Some("mcp.mcptest.report_rows".into()),
            None,
            Some(ToolStatus::Running),
            None,
            None,
        ))),
        text("Looking. "),
        event(ExecutionUpdate::Tool(
            ToolCallUpdate::new(id, None, None, Some(ToolStatus::Completed), None, None)
                .with_content(vec![ToolContent::text("Two rows.")]),
        )),
        text("Found two."),
    ];
    let shown = committed_tool_view(&events);
    let parts: Vec<_> = shown.messages[0]
        .parts
        .iter()
        .map(|part| (part.kind.as_str(), part.offset))
        .collect();
    assert_eq!(parts, vec![("tool", 0), ("text", 1)]);
    assert_eq!(shown.messages[0].parts[1].text, "Looking. Found two.");
    assert_eq!(shown.tools.len(), 1);
    assert_eq!(shown.tools[0].title, "mcp.mcptest.report_rows");
    assert_eq!(shown.tools[0].status, "completed");
    assert_eq!(shown.tools[0].details, "Two rows.");
}

/// Row: a call is named by its turn and its id together, so the same id in
/// two turns is two calls, a part in each. The other way: within one turn it
/// is one call (the rows above).
#[test]
fn one_tool_id_in_two_turns_is_a_part_in_each() {
    let in_turn = |turn: &str| {
        let execution = ExecutionId::new(turn).unwrap();
        [Some(ToolStatus::Running), Some(ToolStatus::Completed)]
            .into_iter()
            .map(|status| {
                ExecutionEvent::new(
                    execution.clone(),
                    ExecutionUpdate::Tool(ToolCallUpdate::new(
                        ToolCallId::new("call").unwrap(),
                        None,
                        None,
                        status,
                        None,
                        None,
                    )),
                )
            })
            .collect::<Vec<_>>()
    };
    let mut snapshot = completed_snapshot("first", in_turn("first"));
    let mut second = snapshot.invocations[0].clone();
    second.request.execution_id = ExecutionId::new("second").unwrap();
    second.events = in_turn("second");
    snapshot.invocations.push(second);
    let capabilities = projection().read().capabilities;
    let shown =
        bound_view(Projection::new("conversation".into(), capabilities, Some(&snapshot)).read());
    assert_eq!(shown.messages.len(), 2);
    for turn in 0..2 {
        assert_eq!(tool_parts(&shown, turn), vec![("call".into(), 0)]);
    }
    assert_eq!(shown.tools.len(), 2);
}

/// Row: a call among many keeps its row, and a later update finds it without
/// a second part.
#[test]
fn a_later_update_finds_its_call_among_many() {
    let mut events: Vec<_> = (0..17)
        .map(|call| update(&format!("call-{call}"), Some(ToolStatus::Running)))
        .collect();
    let before = committed_tool_view(&events);
    assert!(before.tools.iter().any(|tool| tool.tool_id == "call-0"));
    events.push(update("call-0", Some(ToolStatus::Completed)));
    let shown = committed_tool_view(&events);
    let parts = tool_parts(&shown, 0);
    assert_eq!(parts.len(), 17);
    assert_eq!(parts.iter().filter(|(id, _)| id == "call-0").count(), 1);
    assert!(shown
        .tools
        .iter()
        .any(|tool| tool.tool_id == "call-0" && tool.status == "completed"));
}

/// Row: a turn holds a part for every call it makes, however many. A
/// call's later update adds no second part. A view lists at most
/// `MAX_VIEW_TOOLS` of them: the older ones are read as earlier.
#[test]
fn every_call_keeps_its_part() {
    let mut events: Vec<_> = (0..512)
        .map(|call| update(&format!("call-{call}"), Some(ToolStatus::Completed)))
        .collect();
    for status in [ToolStatus::Running, ToolStatus::Completed] {
        events.push(update("late", Some(status)));
    }
    events.push(update("call-0", Some(ToolStatus::Completed)));
    let snapshot = completed_snapshot("execution", events.clone());
    let whole = Projection::new(
        "conversation".into(),
        projection().read().capabilities,
        Some(&snapshot),
    )
    .read();
    let parts = tool_parts(&whole, 0);
    assert_eq!(parts.len(), 513);
    assert_eq!(parts.first().map(|(id, _)| id.as_str()), Some("call-0"));
    assert_eq!(parts.last().map(|(id, _)| id.as_str()), Some("late"));
    let shown = committed_tool_view(&events);
    let parts = tool_parts(&shown, 0);
    assert_eq!(parts.len(), MAX_VIEW_TOOLS);
    assert_eq!(shown.tools.len(), MAX_VIEW_TOOLS);
    assert!(shown.earlier && !shown.truncated);
    assert_eq!(
        shown.messages[0].starts_at.map(|at| at.part),
        Some(513 - MAX_VIEW_TOOLS)
    );
    assert_eq!(parts.last().map(|(id, _)| id.as_str()), Some("late"));
    assert!(shown
        .tools
        .iter()
        .any(|tool| tool.tool_id == "late" && tool.status == "completed"));
}

/// A turn's calls in `execution`, each a running update then a completion.
fn calls_in(execution: &str, calls: &[&str]) -> Vec<ExecutionEvent> {
    let execution = ExecutionId::new(execution).unwrap();
    calls
        .iter()
        .flat_map(|call| {
            [Some(ToolStatus::Running), Some(ToolStatus::Completed)].map(|s| (call, s))
        })
        .map(|(call, status)| {
            ExecutionEvent::new(
                execution.clone(),
                ExecutionUpdate::Tool(ToolCallUpdate::new(
                    ToolCallId::new(*call).unwrap(),
                    None,
                    None,
                    status,
                    None,
                    None,
                )),
            )
        })
        .collect()
}

fn restored(snapshot: &SessionSnapshot) -> ConversationView {
    let capabilities = projection().read().capabilities;
    bound_view(Projection::new("conversation".into(), capabilities, Some(snapshot)).read())
}

/// Row: a record replayed onto its turn starts the turn's parts again, so
/// its calls are first seen again and each gets its part back. The other
/// way: replayed once more, still one part per call.
#[test]
fn a_replayed_record_gives_its_calls_their_parts_again() {
    let mut snapshot = completed_snapshot("execution", calls_in("execution", &["call"]));
    let replay = snapshot.invocations[0].clone();
    snapshot.invocations.push(replay.clone());
    snapshot.invocations.push(replay);
    let shown = restored(&snapshot);
    assert_eq!(shown.messages.len(), 1);
    assert_eq!(tool_parts(&shown, 0), vec![("call".into(), 0)]);
}

/// Row: a turn whose message is let go takes its calls with it, so a later
/// update in that execution starts a new message where the call is first
/// seen and gets its part. Reached here by events naming another execution
/// than their record's, the one way a message is let go while events for it
/// can still follow.
#[test]
fn a_call_in_a_turn_let_go_gets_a_part_in_its_new_message() {
    let mut snapshot = completed_snapshot("turn-0", calls_in("turn-0", &["call"]));
    for turn in 1..24 {
        let mut record = snapshot.invocations[0].clone();
        record.request.execution_id = ExecutionId::new(format!("turn-{turn}")).unwrap();
        record.events = Vec::new();
        snapshot.invocations.push(record);
    }
    let last = snapshot.invocations.last_mut().unwrap();
    last.events = calls_in("extra", &["other"]);
    last.events.extend(calls_in("turn-0", &["call"]));
    let shown = restored(&snapshot);
    let turn = shown
        .messages
        .iter()
        .position(|message| message.execution_id == "turn-0")
        .unwrap();
    assert_eq!(tool_parts(&shown, turn), vec![("call".into(), 0)]);
}

fn text_in(chunk: &str, message_id: &str) -> ExecutionEvent {
    event(ExecutionUpdate::Message(
        MessageChunk::text(chunk).with_message_id(MessageId::new(message_id).unwrap()),
    ))
}

fn thought_in(chunk: &str, message_id: &str) -> ExecutionEvent {
    event(ExecutionUpdate::Message(
        MessageChunk::thought(chunk).with_message_id(MessageId::new(message_id).unwrap()),
    ))
}

fn subagent_tool(
    parent_id: &str,
    child_id: &str,
    title: Option<&str>,
    kind: Option<ToolKind>,
    status: Option<ToolStatus>,
    observed_at_ms: u64,
) -> ExecutionEvent {
    event(ExecutionUpdate::SubagentTool {
        parent_id: ToolCallId::new(parent_id).unwrap(),
        update: ToolCallUpdate::new(
            ToolCallId::new(child_id).unwrap(),
            title.map(str::to_owned),
            kind,
            status,
            None,
            None,
        ),
    })
    .with_observed_at_ms(observed_at_ms)
}

#[test]
fn subagent_tool_call_mid_message_keeps_one_text_part_and_attaches_to_parent() {
    let events = vec![
        event(ExecutionUpdate::Tool(ToolCallUpdate::new(
            ToolCallId::new("agent-1").unwrap(),
            Some("Agent".into()),
            Some(ToolKind::Other),
            Some(ToolStatus::Running),
            None,
            None,
        )))
        .with_observed_at_ms(1_000),
        text_in("The answer is ", "msg-1"),
        subagent_tool(
            "agent-1",
            "sub-1",
            Some("Read src/main.rs"),
            Some(ToolKind::Read),
            Some(ToolStatus::Running),
            1_100,
        ),
        text_in("forty-two.", "msg-1"),
        subagent_tool(
            "agent-1",
            "sub-1",
            None,
            None,
            Some(ToolStatus::Completed),
            1_200,
        ),
    ];
    let shown = committed_tool_view(&events);
    let parts: Vec<_> = shown.messages[0]
        .parts
        .iter()
        .map(|part| {
            (
                part.kind.as_str(),
                part.text.as_str(),
                part.tool_id.as_str(),
            )
        })
        .collect();
    assert_eq!(
        parts,
        vec![
            ("tool", "", "agent-1"),
            ("text", "The answer is forty-two.", ""),
        ]
    );
    assert_eq!(
        shown.messages[0].parts[1].message_id.as_deref(),
        Some("msg-1")
    );
    assert_eq!(shown.tools.len(), 1);
    assert_eq!(shown.tools[0].tool_id, "agent-1");
    assert!(!shown.tools[0].steps_cut);
    assert_eq!(shown.tools[0].steps.len(), 1);
    let step = &shown.tools[0].steps[0];
    assert_eq!(step.tool_id, "sub-1");
    assert_eq!(step.title, "Read src/main.rs");
    assert_eq!(step.kind, "read");
    assert_eq!(step.status, "completed");
    assert_eq!(step.started_at_ms, Some(1_100));
    assert_eq!(step.ended_at_ms, Some(1_200));
}

#[test]
fn thought_between_chunks_preserves_append_only_order_and_message_id() {
    let prefix = "A".repeat(400);
    let events = vec![
        text_in(&prefix, "msg-1"),
        thought_in("checking details", "msg-1"),
        text_in("second half.", "msg-1"),
    ];
    let shown = committed_tool_view(&events);
    let parts: Vec<_> = shown.messages[0]
        .parts
        .iter()
        .map(|part| {
            (
                part.kind.as_str(),
                part.text.as_str(),
                part.message_id.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        parts,
        vec![
            ("text", prefix.as_str(), Some("msg-1")),
            ("thought", "checking details", Some("msg-1")),
            ("text", "second half.", Some("msg-1")),
        ]
    );
    let full_size = serde_json::to_vec(&shown).unwrap().len();
    let trimmed = bound_view_within(shown, full_size - 200, false);
    assert!(trimmed.messages[0].starts_at.is_some());
    assert_eq!(
        trimmed.messages[0].parts.last().map(|part| (
            part.kind.as_str(),
            part.text.as_str(),
            part.message_id.as_deref()
        )),
        Some(("text", "second half.", Some("msg-1")))
    );
}

#[test]
fn main_agent_tool_between_chunks_of_same_message_keeps_two_text_parts() {
    let events = vec![
        text_in("Before ", "msg-1"),
        update("main-1", Some(ToolStatus::Completed)),
        text_in("after.", "msg-1"),
    ];
    let shown = committed_tool_view(&events);
    let parts: Vec<_> = shown.messages[0]
        .parts
        .iter()
        .map(|part| {
            (
                part.kind.as_str(),
                part.text.as_str(),
                part.message_id.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        parts,
        vec![
            ("text", "Before ", Some("msg-1")),
            ("tool", "", None),
            ("text", "after.", Some("msg-1")),
        ]
    );
}

#[test]
fn subagent_steps_are_bounded_and_yield_when_view_is_tight() {
    let mut events = vec![event(ExecutionUpdate::Tool(ToolCallUpdate::new(
        ToolCallId::new("agent-1").unwrap(),
        Some("Agent".into()),
        Some(ToolKind::Other),
        Some(ToolStatus::Running),
        None,
        None,
    )))];
    for step_index in 0..(MAX_TOOL_STEPS + 4) {
        events.push(subagent_tool(
            "agent-1",
            &format!("sub-{step_index}"),
            Some(&format!("Step {step_index} {}", "x".repeat(40))),
            Some(ToolKind::Read),
            Some(ToolStatus::Completed),
            1_000 + step_index as u64,
        ));
    }
    let shown = committed_tool_view(&events);
    assert_eq!(shown.tools.len(), 1);
    assert_eq!(shown.tools[0].steps.len(), MAX_TOOL_STEPS);
    assert!(shown.tools[0].steps_cut);

    let full_size = serde_json::to_vec(&shown).unwrap().len();
    let tight = bound_view_within(shown, full_size - 500, false);
    assert_eq!(tight.tools.len(), 1);
    assert!(tight.tools[0].steps.is_empty());
    assert!(tight.tools[0].steps_cut);
}
