use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

pub const PLAN_SERVER: &str = "nessa-agents";
pub const PLAN_TOOL: &str = "update_plan";
pub const MAX_PLAN_STEPS: usize = 64;
pub const MAX_PLAN_TEXT_CHARS: usize = 200;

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

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ConversationAgentPlan {
    pub version: String,
    #[serde(rename = "turnId")]
    pub execution_id: String,
    pub steps: Vec<ConversationPlanStep>,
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
    Ok(steps)
}

pub fn finished(steps: &[ConversationPlanStep]) -> bool {
    !steps.is_empty()
        && steps.iter().all(|step| {
            matches!(
                step.status,
                ConversationPlanStatus::Done | ConversationPlanStatus::Skipped
            )
        })
}

#[cfg(test)]
#[path = "../tests/plan.rs"]
mod tests;
