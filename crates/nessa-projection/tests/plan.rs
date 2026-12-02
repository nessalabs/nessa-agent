//! The plan a view shows: the newest accepted `update_plan` call, read with
//! the plan's own check, and kept past the turns the view lists.

use super::tests::{completed_snapshot, projection, scheduled};
use crate::projection::{bound_view, PlanSeed, Projection};
use nessa_protocol::conversation::plan::{ConversationPlanStatus, PLAN_SERVER, PLAN_TOOL};
use nessa_protocol::conversation::view::ConversationView;
use nessa_sdk::application::agent_execution::executions::{ExecutionEvent, ExecutionUpdate};
use nessa_sdk::application::agent_execution::sessions::SessionSnapshot;
use nessa_sdk::domain::agent_execution::executions::{ExecutionId, InvocationStage, MessageChunk};
use nessa_sdk::domain::agent_execution::prompts::{MessageSender, PromptText, UserMessage};
use nessa_sdk::domain::agent_execution::tools::{
    McpCallArguments, McpTool, ToolCallId, ToolCallInput, ToolCallUpdate, ToolStatus,
};
use std::collections::HashSet;

enum Call {
    Plan(&'static str, ToolStatus, String),
    Codex(&'static str, String),
    Other(&'static str),
}

fn call(tool: &'static str, status: ToolStatus, arguments: &str) -> Call {
    Call::Plan(tool, status, arguments.to_owned())
}

fn plan(steps: &[(&str, &str)]) -> String {
    serde_json::json!({
        "steps": steps
            .iter()
            .map(|(text, status)| serde_json::json!({"text": text, "status": status}))
            .collect::<Vec<_>>()
    })
    .to_string()
}

fn events(turn: &str, calls: &[Call]) -> Vec<ExecutionEvent> {
    let id = ExecutionId::new(turn).unwrap();
    let mut events = vec![ExecutionEvent::new(
        id.clone(),
        ExecutionUpdate::Message(MessageChunk::text(format!("working on {turn}"))),
    )];
    for call in calls {
        let update = match call {
            Call::Plan(tool, status, arguments) => ToolCallUpdate::new(
                ToolCallId::new(*tool).unwrap(),
                Some(PLAN_TOOL.into()),
                None,
                Some(*status),
                None,
                None,
            )
            .with_mcp_tool(McpTool::new(PLAN_SERVER, PLAN_TOOL).unwrap())
            .with_mcp_arguments(McpCallArguments::new(arguments.as_str()).unwrap()),
            Call::Codex(tool, arguments) => ToolCallUpdate::new(
                ToolCallId::new(*tool).unwrap(),
                Some(PLAN_TOOL.into()),
                None,
                Some(ToolStatus::Completed),
                None,
                None,
            )
            .with_mcp_tool(McpTool::new(PLAN_SERVER, PLAN_TOOL).unwrap())
            .with_input(
                ToolCallInput::new(format!(
                    r#"{{"server":"{PLAN_SERVER}","tool":"{PLAN_TOOL}","arguments":{arguments}}}"#
                ))
                .unwrap(),
            ),
            Call::Other(tool) => ToolCallUpdate::new(
                ToolCallId::new(*tool).unwrap(),
                Some("Read".into()),
                None,
                Some(ToolStatus::Completed),
                None,
                None,
            ),
        };
        events.push(ExecutionEvent::new(
            id.clone(),
            ExecutionUpdate::Tool(update),
        ));
    }
    events
}

/// A finished conversation of these turns, in order: an id and its calls.
fn chat(turns: &[(&str, Vec<Call>)]) -> SessionSnapshot {
    let turns: Vec<(String, &Vec<Call>)> = turns
        .iter()
        .map(|(turn, calls)| ((*turn).to_owned(), calls))
        .collect();
    owned_chat(&turns)
}

fn owned_chat(turns: &[(String, &Vec<Call>)]) -> SessionSnapshot {
    let mut snapshot = completed_snapshot("turn", Vec::new());
    let template = snapshot.invocations[0].clone();
    snapshot.invocations.clear();
    for (turn, calls) in turns {
        let mut record = template.clone();
        record.request.execution_id = ExecutionId::new(turn.as_str()).unwrap();
        record.request.user_message =
            UserMessage::text_only(PromptText::new(format!("asked {turn}")).unwrap());
        record.events = events(turn, calls);
        snapshot.invocations.push(record);
    }
    snapshot
}

fn view_of(snapshot: &SessionSnapshot) -> ConversationView {
    bound_view(
        Projection::new(
            "conversation".into(),
            projection().read().capabilities,
            Some(snapshot),
        )
        .read(),
    )
}

fn texts(view: &ConversationView) -> Vec<String> {
    view.plan
        .as_ref()
        .map(|plan| plan.steps.iter().map(|step| step.text.clone()).collect())
        .unwrap_or_default()
}

#[test]
fn the_newest_accepted_call_is_the_plan_and_every_call_keeps_its_row() {
    let first = plan(&[("read", "done"), ("write", "in_progress")]);
    let refused = r#"{"steps":[{"text":"two\nlines","status":"done"}]}"#;
    let snapshot = chat(&[(
        "turn-0",
        vec![
            Call::Plan("p1", ToolStatus::Completed, first),
            Call::Other("read"),
            call("p2", ToolStatus::Failed, refused),
            call("p3", ToolStatus::Completed, refused),
        ],
    )]);
    let view = view_of(&snapshot);
    let shown = view.plan.as_ref().unwrap();
    assert_eq!(shown.version, "turn-0/p1");
    assert_eq!(shown.execution_id, "turn-0");
    assert_eq!(texts(&view), ["read", "write"]);
    assert_eq!(shown.steps[1].status, ConversationPlanStatus::InProgress);
    assert!(!shown.running);
    assert_eq!(
        view.tools
            .iter()
            .map(|tool| tool.tool_id.as_str())
            .collect::<Vec<_>>(),
        ["p1", "read", "p2", "p3"]
    );
    let wire = serde_json::to_value(&view).unwrap();
    assert_eq!(wire["plan"]["version"], "turn-0/p1");
    assert_eq!(
        wire["plan"]["steps"][0],
        serde_json::json!({"text": "read", "status": "done"})
    );
}

#[test]
fn a_later_accepted_call_replaces_it_and_an_empty_one_clears_it() {
    let snapshot = chat(&[(
        "turn-0",
        vec![
            call(
                "p1",
                ToolStatus::Completed,
                r#"{"steps":[{"text":"a","status":"pending"}]}"#,
            ),
            Call::Codex(
                "p2",
                r#"{"steps":[{"text":"b","status":"in_progress"}]}"#.into(),
            ),
        ],
    )]);
    let view = view_of(&snapshot);
    assert_eq!(view.plan.as_ref().unwrap().version, "turn-0/p2");
    assert_eq!(texts(&view), ["b"]);
    let cleared = chat(&[(
        "turn-0",
        vec![
            call(
                "p1",
                ToolStatus::Completed,
                r#"{"steps":[{"text":"a","status":"pending"}]}"#,
            ),
            call("p2", ToolStatus::Completed, r#"{"steps":[]}"#),
        ],
    )]);
    assert_eq!(view_of(&cleared).plan, None);
}

#[test]
fn a_finished_plan_goes_when_a_later_turn_starts_and_an_open_one_stays() {
    let done = r#"{"steps":[{"text":"a","status":"done"},{"text":"b","status":"skipped"}]}"#;
    let open = r#"{"steps":[{"text":"a","status":"done"},{"text":"b","status":"failed"}]}"#;
    assert!(view_of(&chat(&[(
        "turn-0",
        vec![call("p", ToolStatus::Completed, done)]
    )]))
    .plan
    .is_some());
    let later = chat(&[
        ("turn-0", vec![call("p", ToolStatus::Completed, done)]),
        ("turn-1", vec![]),
    ]);
    assert_eq!(view_of(&later).plan, None);
    let open_later = chat(&[
        ("turn-0", vec![call("p", ToolStatus::Completed, open)]),
        ("turn-1", vec![]),
    ]);
    assert_eq!(texts(&view_of(&open_later)), ["a", "b"]);
    let mut resumed = later.clone();
    resumed.invocations[1].resumed_from = Some(ExecutionId::new("turn-0").unwrap());
    assert!(view_of(&resumed).plan.is_some());
    let mut continued = later.clone();
    continued.invocations[1].request.user_message = continued.invocations[1]
        .request
        .user_message
        .clone()
        .sent_by(MessageSender::Internal);
    assert!(
        view_of(&continued).plan.is_some(),
        "Nessa's own continuation"
    );
}

#[test]
fn the_plan_outlives_the_turns_the_view_lists() {
    let open = r#"{"steps":[{"text":"first","status":"in_progress"}]}"#;
    let first = vec![call("p", ToolStatus::Completed, open)];
    let read = vec![Call::Other("read")];
    let mut turns = vec![("turn-0".to_owned(), &first)];
    for index in 1..40 {
        turns.push((format!("turn-{index}"), &read));
    }
    let view = view_of(&owned_chat(&turns));
    assert!(view
        .messages
        .iter()
        .all(|message| message.execution_id != "turn-0"));
    assert_eq!(texts(&view), ["first"]);
    assert_eq!(view.plan.as_ref().unwrap().version, "turn-0/p");
}

/// A finished plan, then turns past the window: steering messages into the
/// turn after it keep it hidden, and into its own turn keep it shown.
#[test]
fn a_finished_plan_stays_hidden_when_the_turn_after_it_leaves_the_window() {
    let done = r#"{"steps":[{"text":"a","status":"done"}]}"#;
    for (into, internal, shown) in [
        ("turn-1", false, false),
        ("turn-1", true, true),
        ("turn-0", false, true),
    ] {
        let mut snapshot = if into == "turn-1" {
            chat(&[
                ("turn-0", vec![call("p", ToolStatus::Completed, done)]),
                ("turn-1", vec![]),
            ])
        } else {
            chat(&[("turn-0", vec![call("p", ToolStatus::Completed, done)])])
        };
        if internal {
            snapshot.invocations[1].request.user_message = snapshot.invocations[1]
                .request
                .user_message
                .clone()
                .sent_by(MessageSender::Internal);
        }
        for index in 0..30 {
            snapshot.invocations.push(scheduled(
                &format!("steer-{index}"),
                InvocationStage::Injected,
                Some(into),
            ));
        }
        let view = view_of(&snapshot);
        assert!(view
            .messages
            .iter()
            .all(|message| message.steering_target.is_some()));
        assert_eq!(
            view.plan.is_some(),
            shown,
            "steering into {into}, internal {internal}"
        );
    }
}

/// A replacement from the same, longer history reads only the turns that
/// left the window since: the seed it carries stands for the rest.
#[test]
fn a_replacement_reads_only_the_turns_that_left_the_window_since() {
    let open = r#"{"steps":[{"text":"first","status":"in_progress"}]}"#;
    let first = vec![call("p", ToolStatus::Completed, open)];
    let none = vec![];
    let history = |turns: usize| {
        let mut list = vec![("turn-0".to_owned(), &first)];
        for index in 1..turns {
            list.push((format!("turn-{index}"), &none));
        }
        owned_chat(&list)
    };
    let fold = |snapshot: &SessionSnapshot, seed: Option<PlanSeed>| {
        Projection::from_snapshot(
            "conversation".into(),
            projection().read().capabilities,
            Some(snapshot),
            HashSet::new(),
            None,
            seed,
        )
    };
    let before = fold(&history(30), None);
    assert_eq!(before.plan_seed.scanned, 6);
    let after = fold(&history(40), Some(before.plan_seed.clone()));
    assert_eq!(after.plan_seed.scanned, 16);
    assert_eq!(after.read().plan.unwrap().version, "turn-0/p");
    let unread = PlanSeed {
        scanned: 6,
        plan: None,
    };
    assert_eq!(fold(&history(40), Some(unread)).read().plan, None);
    let shorter = PlanSeed {
        scanned: 100,
        plan: None,
    };
    assert!(fold(&history(40), Some(shorter)).read().plan.is_some());
}

#[derive(Clone, Copy, Debug)]
enum Kind {
    Open,
    Finished,
    Empty,
    Malformed,
    Refused,
    Elsewhere,
}

const KINDS: [Kind; 6] = [
    Kind::Open,
    Kind::Finished,
    Kind::Empty,
    Kind::Malformed,
    Kind::Refused,
    Kind::Elsewhere,
];

fn made(kind: Kind, tool: &'static str) -> Call {
    match kind {
        Kind::Open => call(tool, ToolStatus::Completed, &plan(&[(tool, "in_progress")])),
        Kind::Finished => call(tool, ToolStatus::Completed, &plan(&[(tool, "done")])),
        Kind::Empty => call(tool, ToolStatus::Completed, r#"{"steps":[]}"#),
        Kind::Malformed => call(tool, ToolStatus::Completed, &plan(&[(tool, "completed")])),
        Kind::Refused => call(tool, ToolStatus::Failed, &plan(&[(tool, "done")])),
        Kind::Elsewhere => Call::Other(tool),
    }
}

/// Every conversation of one to three turns, the last running or not, and
/// up to three calls of every kind placed in turn order: the view's plan is
/// the newest accepted call, none for an empty one or for a finished one a
/// later turn followed, and it runs exactly while the last turn does.
#[test]
fn the_plan_shown_is_the_newest_accepted_call_in_every_small_conversation() {
    const TOOLS: [&str; 3] = ["c0", "c1", "c2"];
    let mut checked = 0;
    for turns in 1..=3usize {
        for length in 0..=3usize {
            for kinds in 0..KINDS.len().pow(length as u32) {
                let kinds: Vec<Kind> = (0..length)
                    .map(|at| KINDS[kinds / KINDS.len().pow(at as u32) % KINDS.len()])
                    .collect();
                for places in 0..turns.pow(length as u32) {
                    let places: Vec<usize> = (0..length)
                        .map(|at| places / turns.pow(at as u32) % turns)
                        .collect();
                    if places.windows(2).any(|pair| pair[0] > pair[1]) {
                        continue;
                    }
                    for running in [false, true] {
                        let ids: Vec<String> =
                            (0..turns).map(|turn| format!("turn-{turn}")).collect();
                        let calls: Vec<Vec<Call>> = (0..turns)
                            .map(|turn| {
                                (0..length)
                                    .filter(|at| places[*at] == turn)
                                    .map(|at| made(kinds[at], TOOLS[at]))
                                    .collect()
                            })
                            .collect();
                        let owned: Vec<(String, &Vec<Call>)> =
                            ids.iter().cloned().zip(calls.iter()).collect();
                        let mut snapshot = owned_chat(&owned);
                        let mut live = HashSet::new();
                        if running {
                            snapshot.invocations.last_mut().unwrap().result = None;
                            live.insert(ids[turns - 1].clone());
                        }
                        let view = bound_view(
                            Projection::from_snapshot(
                                "conversation".into(),
                                projection().read().capabilities,
                                Some(&snapshot),
                                live,
                                None,
                                None,
                            )
                            .read(),
                        );
                        let newest = (0..length).rev().find(|at| {
                            matches!(kinds[*at], Kind::Open | Kind::Finished | Kind::Empty)
                        });
                        let expected = newest
                            .filter(|at| !matches!(kinds[*at], Kind::Empty))
                            .filter(|at| {
                                !(matches!(kinds[*at], Kind::Finished) && places[*at] + 1 < turns)
                            })
                            .map(|at| (format!("{}/{}", ids[places[at]], TOOLS[at]), running));
                        let shown = view
                            .plan
                            .as_ref()
                            .map(|plan| (plan.version.clone(), plan.running));
                        assert_eq!(
                            shown, expected,
                            "turns {turns}, calls {kinds:?} in {places:?}, running {running}"
                        );
                        checked += 1;
                    }
                }
            }
        }
    }
    assert!(checked > 4000, "{checked}");
}
