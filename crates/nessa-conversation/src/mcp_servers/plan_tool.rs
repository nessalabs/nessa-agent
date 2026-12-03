//! `update_plan`: the agent's plan, drawn natively in the chat's composer
//! tray. This handler is the plan's one authority: it checks the plan with
//! `nessa_protocol::conversation::plan::checked` and records the accepted
//! plan in the conversation's saved history, which the view reads.
//!
//! ```text
//! update_plan ──admit──▶ checked ──agent_record_plan──▶ SessionSnapshot::plan ──▶ view.plan
//! ```
use crate::application::{AgentToolRequest, ConversationService};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_protocol::conversation::plan::{
    self, ConversationPlanStatus, ConversationPlanStep, MAX_PLAN_STEPS, MAX_PLAN_TEXT_CHARS,
    PLAN_TOOL,
};
use nessa_sdk::application::agent_execution::sessions::PlanSteps;
use serde_json::{json, Value};
use tokio::sync::watch;

pub(super) fn is_plan_tool(tool: &str) -> bool {
    tool == PLAN_TOOL
}

pub(super) fn definition() -> Value {
    json!({
        "name": PLAN_TOOL,
        "description": format!("Keep the person's view of your plan current. Give every step of the plan in order, each a few words of what it is and its status: pending (not started), in_progress (being worked on now), done, failed (could not be done) or skipped (you decided not to do it after all). Add a one-line note to a failed or skipped step saying why. The plan shows above the chat's composer, where the person always sees it. Call it when you start work that takes more than a couple of steps, and again whenever a step starts, finishes, fails or is dropped: each call replaces the whole plan. Keep a skipped step in the list rather than removing it. Use this tool rather than a todo or plan tool of your own. At most {MAX_PLAN_STEPS} steps and {} bytes in all; a step's text and note are one line of at most {MAX_PLAN_TEXT_CHARS} characters (plan_too_long, plan_step_text, plan_step_note). An empty list clears the plan.", PlanSteps::MAX_BYTES),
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

/// The plan's checked steps, and the same steps as the record saves them,
/// within the record's own bound.
fn recorded(arguments: Value) -> Result<(Vec<ConversationPlanStep>, PlanSteps), String> {
    let steps = checked(arguments)?;
    let encoded = serde_json::to_string(&steps).map_err(|_| "invalid_request".to_owned())?;
    let saved = PlanSteps::new(encoded).map_err(|_| "plan_too_long".to_owned())?;
    Ok((steps, saved))
}

/// Checks the plan, admits the turn, and records the plan for it.
pub(super) async fn run(
    service: ConversationService,
    source: ConversationId,
    call: String,
    arguments: Value,
    stop: watch::Receiver<bool>,
) -> Result<Value, String> {
    let (steps, saved) = recorded(arguments)?;
    let command = super::conversation_tools::identity(&source, &call, PLAN_TOOL);
    let admitted = service
        .admit_agent_tool(
            source,
            call.clone(),
            PLAN_TOOL.to_owned(),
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
        .agent_record_plan(&admitted, saved)
        .await
        .map_err(|error| error.code().to_owned())?;
    Ok(answer(&steps))
}

fn answer(steps: &[ConversationPlanStep]) -> Value {
    let settled = steps
        .iter()
        .filter(|step| {
            matches!(
                step.status,
                ConversationPlanStatus::Done | ConversationPlanStatus::Skipped
            )
        })
        .count();
    json!({
        "shown": true,
        "steps": steps.len(),
        "settled": settled,
        "next": "The person sees this plan above the composer. Call update_plan again as soon as a step starts, finishes, fails or is dropped.",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(text: &str, status: &str) -> Value {
        json!({"text": text, "status": status})
    }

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
        let steps = checked(json!({"steps": [
            step("a", "pending"), step("b", "in_progress"), step("c", "done"),
            {"text": "d", "status": "failed", "note": "403"},
            {"text": "e", "status": "skipped", "note": "not needed"},
        ]}))
        .unwrap();
        let answered = answer(&steps);
        assert_eq!(answered["steps"], 5);
        assert_eq!(answered["settled"], 2);
    }

    #[test]
    fn an_empty_plan_clears_it() {
        assert_eq!(answer(&checked(json!({"steps": []})).unwrap())["steps"], 0);
    }

    #[test]
    fn refusals_are_the_plans_own() {
        assert_eq!(
            checked(json!({"steps": [step("two\nlines", "done")]})).unwrap_err(),
            "plan_step_text"
        );
        assert_eq!(checked(json!([])).unwrap_err(), "invalid_request");
    }

    #[test]
    fn a_plan_past_the_records_byte_bound_is_too_long() {
        let wide = "語".repeat(MAX_PLAN_TEXT_CHARS);
        let steps: Vec<Value> = (0..MAX_PLAN_STEPS)
            .map(|_| json!({"text": wide, "status": "failed", "note": wide}))
            .collect();
        assert_eq!(
            recorded(json!({"steps": steps})).unwrap_err(),
            "plan_too_long"
        );
        let fits: Vec<Value> = (0..MAX_PLAN_STEPS)
            .map(|_| step("short step", "pending"))
            .collect();
        let (steps, saved) = recorded(json!({"steps": fits})).unwrap();
        assert_eq!(saved.as_str(), serde_json::to_string(&steps).unwrap());
    }
}
