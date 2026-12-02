//! An agent's plan: what `update_plan` on Nessa's own agents server takes,
//! what makes one valid, and how a view says which plan a conversation shows.
//! The tool and the projection both read a plan through [`checked`], so a plan
//! the tool refused is never shown and one it showed is never refused.
use super::view::{ConversationMcpTool, ConversationTool};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

pub const PLAN_SERVER: &str = "nessa-agents";
pub const PLAN_TOOL: &str = "update_plan";
pub const MAX_PLAN_STEPS: usize = 64;
/// Characters in one step's text, and in its note.
pub const MAX_PLAN_TEXT_CHARS: usize = 200;
/// Bytes of the checked steps, encoded as the view sends them. A view sends
/// the plan whole, so its size is bounded apart from the transcript's.
pub const MAX_PLAN_BYTES: usize = 16_384;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ConversationPlanStatus {
    Pending,
    InProgress,
    Done,
    Failed,
    Skipped,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ConversationPlanStep {
    pub text: String,
    pub status: ConversationPlanStatus,
    #[serde(
        default,
        deserialize_with = "supplied",
        skip_serializing_if = "Option::is_none"
    )]
    pub note: Option<String>,
}

/// The plan a conversation shows: its newest accepted `update_plan` call,
/// unless that call cleared the plan, or the plan finished and a later turn
/// the person started has begun since.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ConversationAgentPlan {
    /// The call that set it, as `executionId/toolId`. A new call is a new
    /// version, so a reader that hid one version shows the next.
    pub version: String,
    pub execution_id: String,
    pub steps: Vec<ConversationPlanStep>,
    /// The plan's turn, or a later one, is still running.
    pub running: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanRefusal {
    InvalidRequest,
    TooLong,
    StepText,
    StepNote,
}

impl PlanRefusal {
    pub fn code(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::TooLong => "plan_too_long",
            Self::StepText => "plan_step_text",
            Self::StepNote => "plan_step_note",
        }
    }
}

fn supplied<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    String::deserialize(deserializer).map(Some)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlanUpdate {
    steps: Vec<ConversationPlanStep>,
}

fn one_line(text: &str) -> Option<String> {
    let trimmed = text.trim();
    (!trimmed.is_empty()
        && trimmed.chars().count() <= MAX_PLAN_TEXT_CHARS
        && !trimmed.chars().any(char::is_control))
    .then(|| trimmed.to_owned())
}

/// The plan `arguments` give, each text and note trimmed, or why it is
/// refused. An empty list is a valid plan: it clears the one shown.
pub fn checked(arguments: Value) -> Result<Vec<ConversationPlanStep>, PlanRefusal> {
    if !arguments.is_object() {
        return Err(PlanRefusal::InvalidRequest);
    }
    let plan: PlanUpdate =
        serde_json::from_value(arguments).map_err(|_| PlanRefusal::InvalidRequest)?;
    if plan.steps.len() > MAX_PLAN_STEPS {
        return Err(PlanRefusal::TooLong);
    }
    let steps = plan
        .steps
        .into_iter()
        .map(|step| {
            let text = one_line(&step.text).ok_or(PlanRefusal::StepText)?;
            let note = match step.note {
                Some(note) => Some(one_line(&note).ok_or(PlanRefusal::StepNote)?),
                None => None,
            };
            Ok(ConversationPlanStep {
                text,
                status: step.status,
                note,
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let bytes = serde_json::to_vec(&steps).map_or(usize::MAX, |encoded| encoded.len());
    if bytes > MAX_PLAN_BYTES {
        return Err(PlanRefusal::TooLong);
    }
    Ok(steps)
}

/// Every step is done or skipped.
pub fn finished(steps: &[ConversationPlanStep]) -> bool {
    !steps.is_empty()
        && steps.iter().all(|step| {
            matches!(
                step.status,
                ConversationPlanStatus::Done | ConversationPlanStatus::Skipped
            )
        })
}

pub fn is_plan_call(mcp: Option<&ConversationMcpTool>) -> bool {
    mcp.is_some_and(|mcp| mcp.server == PLAN_SERVER && mcp.tool == PLAN_TOOL)
}

/// The arguments a plan call was made with: as the gateway's MCP connection
/// saw them, else as the agent reported its input. Codex reports an MCP
/// call's input as `{server, tool, arguments}`; the others report the
/// arguments bare.
pub fn plan_arguments(tool: &ConversationTool) -> Option<Value> {
    let object = |text: &str| {
        serde_json::from_str::<Value>(text)
            .ok()
            .filter(Value::is_object)
    };
    if let Some(arguments) = tool
        .mcp
        .as_ref()
        .and_then(|mcp| mcp.arguments_json.as_deref())
        .and_then(object)
    {
        return Some(arguments);
    }
    let input = object(&tool.input)?;
    let wrapped = input.get("server").is_some_and(Value::is_string)
        && input.get("tool").is_some_and(Value::is_string)
        && input.get("arguments").is_some_and(Value::is_object);
    Some(if wrapped {
        input["arguments"].clone()
    } else {
        input
    })
}

#[cfg(test)]
#[path = "../../tests/conversation/plan.rs"]
mod tests;
