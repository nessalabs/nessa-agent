//! The plan a view shows: the plan the conversation's history holds, as
//! `update_plan` recorded it. The projection reads it and decides only
//! whether it shows and whether its turn is still running.

use super::tests::{completed_snapshot, projection, scheduled};
use crate::projection::{bound_view, Projection};
use nessa_protocol::conversation::plan::{ConversationPlanStatus, PLAN_SERVER, PLAN_TOOL};
use nessa_protocol::conversation::view::ConversationView;
use nessa_sdk::application::agent_execution::executions::{ExecutionEvent, ExecutionUpdate};
use nessa_sdk::application::agent_execution::sessions::{PlanRecord, PlanSteps, SessionSnapshot};
use nessa_sdk::domain::agent_execution::executions::{ExecutionId, InvocationStage, MessageChunk};
use nessa_sdk::domain::agent_execution::prompts::{MessageSender, PromptText, UserMessage};
use nessa_sdk::domain::agent_execution::tools::{
    McpCallArguments, McpTool, ToolCallId, ToolCallUpdate, ToolStatus,
};
use std::collections::HashSet;

fn steps(steps: &[(&str, &str)]) -> String {
    serde_json::Value::Array(
        steps
            .iter()
            .map(|(text, status)| serde_json::json!({"text": text, "status": status}))
            .collect(),
    )
    .to_string()
}

fn record(turn: &str, sequence: u64, json: &str) -> PlanRecord {
    PlanRecord {
        turn: ExecutionId::new(turn).unwrap(),
        sequence,
        steps: PlanSteps::new(json).unwrap(),
    }
}

/// A finished conversation of these turns, in order, each with one reply.
fn chat(turns: &[&str]) -> SessionSnapshot {
    let mut snapshot = completed_snapshot("turn", Vec::new());
    let template = snapshot.invocations[0].clone();
    snapshot.invocations.clear();
    for turn in turns {
        let mut record = template.clone();
        let id = ExecutionId::new(*turn).unwrap();
        record.request.execution_id = id.clone();
        record.request.user_message =
            UserMessage::text_only(PromptText::new(format!("asked {turn}")).unwrap());
        record.events = vec![ExecutionEvent::new(
            id,
            ExecutionUpdate::Message(MessageChunk::text(format!("working on {turn}"))),
        )];
        snapshot.invocations.push(record);
    }
    snapshot
}

fn fold(snapshot: &SessionSnapshot, live: HashSet<String>) -> ConversationView {
    bound_view(
        Projection::from_snapshot(
            "conversation".into(),
            projection().read().capabilities,
            Some(snapshot),
            live,
            None,
        )
        .read(),
    )
}

fn view_of(snapshot: &SessionSnapshot) -> ConversationView {
    fold(snapshot, HashSet::new())
}

fn texts(view: &ConversationView) -> Vec<String> {
    view.plan
        .as_ref()
        .map(|plan| plan.steps.iter().map(|step| step.text.clone()).collect())
        .unwrap_or_default()
}

/// The saved record is the plan; the call that made it keeps its row, and
/// what the call's own arguments say is not read.
#[test]
fn the_saved_plan_is_the_plan_and_its_call_keeps_its_row() {
    let mut snapshot = chat(&["turn-0"]);
    let id = ExecutionId::new("turn-0").unwrap();
    snapshot.invocations[0].events.push(ExecutionEvent::new(
        id,
        ExecutionUpdate::Tool(
            ToolCallUpdate::new(
                ToolCallId::new("p1").unwrap(),
                Some(PLAN_TOOL.into()),
                None,
                Some(ToolStatus::Completed),
                None,
                None,
            )
            .with_mcp_tool(McpTool::new(PLAN_SERVER, PLAN_TOOL).unwrap())
            .with_mcp_arguments(
                McpCallArguments::new(r#"{"steps":[{"text":"stale","status":"done"}]}"#).unwrap(),
            ),
        ),
    ));
    snapshot.plan = Some(record(
        "turn-0",
        2,
        &steps(&[("read", "done"), ("write", "in_progress")]),
    ));
    let view = view_of(&snapshot);
    let shown = view.plan.as_ref().unwrap();
    assert_eq!(shown.version, "turn-0/2");
    assert_eq!(shown.execution_id, "turn-0");
    assert_eq!(texts(&view), ["read", "write"]);
    assert_eq!(shown.steps[1].status, ConversationPlanStatus::InProgress);
    assert!(!shown.running);
    assert_eq!(view.tools.len(), 1);
    assert_eq!(view.tools[0].tool_id, "p1");
    let wire = serde_json::to_value(&view).unwrap();
    assert_eq!(wire["plan"]["version"], "turn-0/2");
    assert_eq!(
        wire["plan"]["steps"][0],
        serde_json::json!({"text": "read", "status": "done"})
    );
    snapshot.plan = None;
    assert_eq!(view_of(&snapshot).plan, None);
}

#[test]
fn an_empty_plan_shows_nothing() {
    let mut snapshot = chat(&["turn-0"]);
    snapshot.plan = Some(record("turn-0", 1, "[]"));
    assert_eq!(view_of(&snapshot).plan, None);
}

#[test]
fn a_finished_plan_goes_when_the_person_starts_a_later_turn_and_an_open_one_stays() {
    let done = steps(&[("a", "done"), ("b", "skipped")]);
    let open = steps(&[("a", "done"), ("b", "failed")]);
    let mut alone = chat(&["turn-0"]);
    alone.plan = Some(record("turn-0", 1, &done));
    assert!(view_of(&alone).plan.is_some());
    let mut later = chat(&["turn-0", "turn-1"]);
    later.plan = Some(record("turn-0", 1, &done));
    assert_eq!(view_of(&later).plan, None);
    let mut open_later = later.clone();
    open_later.plan = Some(record("turn-0", 1, &open));
    assert_eq!(texts(&view_of(&open_later)), ["a", "b"]);
    let mut resumed = later.clone();
    resumed.invocations[1].resumed_from = Some(ExecutionId::new("turn-0").unwrap());
    assert!(view_of(&resumed).plan.is_some(), "a turn sent again");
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
    let names: Vec<String> = (0..40).map(|index| format!("turn-{index}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut snapshot = chat(&names);
    snapshot.plan = Some(record("turn-0", 3, &steps(&[("first", "in_progress")])));
    let view = view_of(&snapshot);
    assert!(view
        .messages
        .iter()
        .all(|message| message.execution_id != "turn-0"));
    assert_eq!(texts(&view), ["first"]);
    assert_eq!(view.plan.as_ref().unwrap().version, "turn-0/3");
}

/// A finished plan, then turns past the window: steering messages into the
/// turn after it keep it hidden, and into its own turn keep it shown.
#[test]
fn a_finished_plan_stays_hidden_when_the_turn_after_it_leaves_the_window() {
    let done = steps(&[("a", "done")]);
    for (into, internal, shown) in [
        ("turn-1", false, false),
        ("turn-1", true, true),
        ("turn-0", false, true),
    ] {
        let mut snapshot = if into == "turn-1" {
            chat(&["turn-0", "turn-1"])
        } else {
            chat(&["turn-0"])
        };
        snapshot.plan = Some(record("turn-0", 1, &done));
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

#[derive(Clone, Copy, Debug)]
enum Plan {
    Open,
    Finished,
    Empty,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Later {
    Person,
    Internal,
    Resumed,
    Steering,
}

const PLANS: [Plan; 3] = [Plan::Open, Plan::Finished, Plan::Empty];
const LATER: [Later; 4] = [
    Later::Person,
    Later::Internal,
    Later::Resumed,
    Later::Steering,
];

/// Every conversation of one to four turns, with no plan or a plan of every
/// kind on any turn, every kind of turn after the first, and the last turn
/// running or not: the plan shows exactly when the history holds one with
/// steps that is open, or finished with no turn the person started after
/// its own, and it runs exactly while the last turn does.
#[test]
fn the_plan_shows_exactly_by_its_rule_in_every_small_conversation() {
    let mut checked = 0;
    for turns in 1..=4usize {
        for kinds in 0..LATER.len().pow(turns as u32 - 1) {
            let later: Vec<Later> = (0..turns - 1)
                .map(|at| LATER[kinds / LATER.len().pow(at as u32) % LATER.len()])
                .collect();
            for place in 0..=turns {
                for plan in PLANS {
                    for running in [false, true] {
                        if running && later.last() == Some(&Later::Steering) {
                            continue;
                        }
                        let ids: Vec<String> =
                            (0..turns).map(|turn| format!("turn-{turn}")).collect();
                        let names: Vec<&str> = ids.iter().map(String::as_str).collect();
                        let mut snapshot = chat(&names);
                        for (at, kind) in later.iter().enumerate() {
                            let turn = at + 1;
                            match kind {
                                Later::Person => {}
                                Later::Internal => {
                                    let record = &mut snapshot.invocations[turn];
                                    record.request.user_message = record
                                        .request
                                        .user_message
                                        .clone()
                                        .sent_by(MessageSender::Internal);
                                }
                                Later::Resumed => {
                                    snapshot.invocations[turn].resumed_from =
                                        Some(ExecutionId::new(&ids[turn - 1]).unwrap());
                                }
                                Later::Steering => {
                                    snapshot.invocations[turn] = scheduled(
                                        &ids[turn],
                                        InvocationStage::Injected,
                                        Some(&ids[turn - 1]),
                                    );
                                }
                            }
                        }
                        let json = match plan {
                            Plan::Open => steps(&[("a", "done"), ("b", "pending")]),
                            Plan::Finished => steps(&[("a", "done"), ("b", "skipped")]),
                            Plan::Empty => "[]".to_owned(),
                        };
                        if place < turns {
                            snapshot.plan = Some(record(&ids[place], 1, &json));
                        }
                        let mut live = HashSet::new();
                        if running {
                            snapshot.invocations.last_mut().unwrap().result = None;
                            live.insert(ids[turns - 1].clone());
                        }
                        let view = fold(&snapshot, live);
                        let superseded = later[place.min(turns - 1)..].contains(&Later::Person);
                        let expected = (place < turns
                            && !matches!(plan, Plan::Empty)
                            && !(matches!(plan, Plan::Finished) && superseded))
                            .then(|| (format!("{}/1", ids[place]), running));
                        let shown = view
                            .plan
                            .as_ref()
                            .map(|plan| (plan.version.clone(), plan.running));
                        assert_eq!(
                            shown, expected,
                            "turns {later:?}, plan {plan:?} on {place}, running {running}"
                        );
                        checked += 1;
                    }
                }
            }
        }
    }
    assert!(checked > 1000, "{checked}");
}
