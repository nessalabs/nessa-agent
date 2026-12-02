//! `update_plan`: the agent's plan for its turn, drawn natively in the chat's
//! composer tray. The call is the record: Nessa keeps nothing beside the
//! saved tool call. What a valid plan is belongs to
//! `nessa_protocol::conversation::plan`, which the view reads the call with.
use nessa_protocol::conversation::plan::{
    self, ConversationPlanStatus, ConversationPlanStep, MAX_PLAN_BYTES, MAX_PLAN_STEPS,
    MAX_PLAN_TEXT_CHARS, PLAN_TOOL,
};
use serde_json::{json, Value};

pub(super) fn is_plan_tool(tool: &str) -> bool {
    tool == PLAN_TOOL
}

pub(super) fn definition() -> Value {
    json!({
        "name": PLAN_TOOL,
        "description": format!("Keep the person's view of your plan current. Give every step of the plan in order, each a few words of what it is and its status: pending (not started), in_progress (being worked on now), done, failed (could not be done) or skipped (you decided not to do it after all). Add a one-line note to a failed or skipped step saying why. The plan shows above the chat's composer, where the person always sees it. Call it when you start work that takes more than a couple of steps, and again whenever a step starts, finishes, fails or is dropped: each call replaces the whole plan. Keep a skipped step in the list rather than removing it. Use this tool rather than a todo or plan tool of your own. At most {MAX_PLAN_STEPS} steps and {MAX_PLAN_BYTES} bytes in all; a step's text and note are one line of at most {MAX_PLAN_TEXT_CHARS} characters (plan_too_long, plan_step_text, plan_step_note). An empty list clears the plan."),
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

pub(super) fn checked(arguments: Value) -> Result<Vec<ConversationPlanStep>, String> {
    plan::checked(arguments).map_err(|refusal| refusal.code().into())
}

pub(super) fn run(arguments: Value) -> Result<Value, String> {
    let steps = checked(arguments)?;
    let settled = steps
        .iter()
        .filter(|step| {
            matches!(
                step.status,
                ConversationPlanStatus::Done | ConversationPlanStatus::Skipped
            )
        })
        .count();
    Ok(json!({
        "shown": true,
        "steps": steps.len(),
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

    #[cfg(unix)]
    #[test]
    fn the_tool_is_served_where_the_view_looks_for_it() {
        assert_eq!(
            super::super::conversation_tools::SERVER_NAME,
            plan::PLAN_SERVER
        );
        assert_eq!(definition()["name"], PLAN_TOOL);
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
    fn refusals_are_the_plans_own() {
        assert_eq!(
            run(json!({"steps": [step("two\nlines", "done")]})).unwrap_err(),
            "plan_step_text"
        );
        assert_eq!(run(json!([])).unwrap_err(), "invalid_request");
    }
}
