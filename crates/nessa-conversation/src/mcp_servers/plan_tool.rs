//! `update_plan`: the agent's plan for its turn, drawn natively in the chat's
//! composer tray. The call is the record: Nessa keeps nothing beside the
//! saved tool call, and the newest successful call in a conversation is its
//! plan. The tool only checks the plan's shape and answers it.
use crate::mcp_servers::owner_ask::parse;
use serde::Deserialize;
use serde_json::{json, Value};

pub const UPDATE_PLAN_TOOL: &str = "update_plan";
pub const MAX_PLAN_STEPS: usize = 64;
pub const MAX_PLAN_TEXT_CHARS: usize = 200;

pub(super) fn is_plan_tool(tool: &str) -> bool {
    tool == UPDATE_PLAN_TOOL
}

pub(super) fn definition() -> Value {
    json!({
        "name": UPDATE_PLAN_TOOL,
        "description": format!("Keep the person's view of your plan current. Give every step of the plan in order, each a few words of what it is and its status: pending (not started), in_progress (being worked on now), done, failed (could not be done) or skipped (you decided not to do it after all). Add a one-line note to a failed or skipped step saying why. The plan shows above the chat's composer, where the person always sees it. Call it when you start work that takes more than a couple of steps, and again whenever a step starts, finishes, fails or is dropped: each call replaces the whole plan. Keep a skipped step in the list rather than removing it. Use this tool rather than a todo or plan tool of your own. At most {MAX_PLAN_STEPS} steps; a step's text and note are one line of at most {MAX_PLAN_TEXT_CHARS} characters (plan_too_long, plan_step_text, plan_step_note). An empty list clears the plan."),
        "inputSchema": {
            "type": "object",
            "properties": {
                "steps": {
                    "type": "array",
                    "maxItems": MAX_PLAN_STEPS,
                    "items": {
                        "type": "object",
                        "properties": {
                            "text": {"type": "string", "minLength": 1, "maxLength": MAX_PLAN_TEXT_CHARS, "description": "What the step is, in a few words."},
                            "status": {"type": "string", "enum": ["pending", "in_progress", "done", "failed", "skipped"]},
                            "note": {"type": "string", "minLength": 1, "maxLength": MAX_PLAN_TEXT_CHARS, "description": "Why it failed or was skipped, in one line."},
                        },
                        "required": ["text", "status"],
                        "additionalProperties": false,
                    },
                },
            },
            "required": ["steps"],
            "additionalProperties": false,
        },
        "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
    })
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(super) enum PlanStatus {
    Pending,
    InProgress,
    Done,
    Failed,
    Skipped,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PlanStep {
    text: String,
    status: PlanStatus,
    #[serde(default, deserialize_with = "crate::mcp_servers::owner_ask::supplied")]
    note: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PlanUpdate {
    steps: Vec<PlanStep>,
}

fn one_line(text: &str) -> bool {
    let trimmed = text.trim();
    !trimmed.is_empty()
        && trimmed.chars().count() <= MAX_PLAN_TEXT_CHARS
        && !trimmed.chars().any(char::is_control)
}

pub(super) fn checked(arguments: Value) -> Result<PlanUpdate, String> {
    let plan: PlanUpdate = parse(arguments)?;
    if plan.steps.len() > MAX_PLAN_STEPS {
        return Err("plan_too_long".into());
    }
    for step in &plan.steps {
        if !one_line(&step.text) {
            return Err("plan_step_text".into());
        }
        if step.note.as_deref().is_some_and(|note| !one_line(note)) {
            return Err("plan_step_note".into());
        }
    }
    Ok(plan)
}

pub(super) fn run(arguments: Value) -> Result<Value, String> {
    let plan = checked(arguments)?;
    let count = |status| {
        plan.steps
            .iter()
            .filter(|step| step.status == status)
            .count()
    };
    let settled = count(PlanStatus::Done) + count(PlanStatus::Skipped);
    Ok(json!({
        "shown": true,
        "steps": plan.steps.len(),
        "settled": settled,
        "next": "The person sees this plan above the composer. Call update_plan again as soon as a step starts, finishes, fails or is dropped.",
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(text: &str, status: &str) -> Value {
        json!({"text": text, "status": status})
    }

    #[test]
    fn every_status_is_accepted_and_counted() {
        let answer = run(json!({"steps": [
            step("a", "pending"), step("b", "in_progress"), step("c", "done"),
            {"text": "d", "status": "failed", "note": "403"},
            {"text": "e", "status": "skipped", "note": "not needed"},
        ]}))
        .unwrap();
        assert_eq!(answer["steps"], 5);
        assert_eq!(answer["settled"], 2);
    }

    #[test]
    fn an_empty_plan_clears_it() {
        assert_eq!(run(json!({"steps": []})).unwrap()["steps"], 0);
    }

    #[test]
    fn refusals_name_what_to_fix() {
        let too_many: Vec<Value> = (0..=MAX_PLAN_STEPS).map(|_| step("x", "pending")).collect();
        assert_eq!(
            run(json!({"steps": too_many})).unwrap_err(),
            "plan_too_long"
        );
        let long = "x".repeat(MAX_PLAN_TEXT_CHARS + 1);
        assert_eq!(
            run(json!({"steps": [step(&long, "done")]})).unwrap_err(),
            "plan_step_text"
        );
        assert_eq!(
            run(json!({"steps": [step("two\nlines", "done")]})).unwrap_err(),
            "plan_step_text"
        );
        assert_eq!(
            run(json!({"steps": [step("  ", "done")]})).unwrap_err(),
            "plan_step_text"
        );
        assert_eq!(
            run(json!({"steps": [{"text": "a", "status": "failed", "note": "a\nb"}]})).unwrap_err(),
            "plan_step_note"
        );
        let edge = "é".repeat(MAX_PLAN_TEXT_CHARS);
        assert!(run(json!({"steps": [step(&edge, "done")]})).is_ok());
        for bad in [
            json!({"steps": [step("a", "completed")]}),
            json!({"steps": [{"text": "a"}]}),
            json!({"steps": [{"text": "a", "status": "done", "extra": 1}]}),
            json!({"steps": [{"text": "a", "status": "done", "note": null}]}),
            json!({}),
            json!([]),
        ] {
            assert_eq!(run(bad).unwrap_err(), "invalid_request");
        }
    }
}
