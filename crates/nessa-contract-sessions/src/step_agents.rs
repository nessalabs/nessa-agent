use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WorkStep {
    #[serde(rename = "planning")]
    Planning,
    #[serde(rename = "plan_review")]
    PlanReview,
    #[serde(rename = "work")]
    Work,
    #[serde(rename = "work_review")]
    WorkReview,
    #[serde(rename = "docs")]
    Docs,
}
impl WorkStep {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Planning => "planning",
            Self::PlanReview => "plan_review",
            Self::Work => "work",
            Self::WorkReview => "work_review",
            Self::Docs => "docs",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StepPick {
    pub agent: String,
    pub model: String,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub effort: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StepAgentsGetParams {
    pub project_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StepAgentsSetParams {
    pub request_id: String,
    pub project_id: String,
    pub steps: Vec<WorkStep>,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub pick: Option<StepPick>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StepAgent {
    pub step: WorkStep,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggested: Option<StepPick>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picked: Option<StepPick>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub used: Option<StepPick>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StepAgents {
    pub project_id: String,
    pub steps: Vec<StepAgent>,
}
