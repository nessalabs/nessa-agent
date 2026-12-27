use crate::domain::{ToolCall, ToolPolicy};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolInitiator<'a> {
    Owner,
    Helper,
    Grant {
        grant: &'a str,
        policy: &'a ToolPolicy,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToolDecision {
    Allow { rules: Vec<String> },
    Refuse { rules: Vec<String> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolPolicyUnavailable;

pub trait ToolPolicyEvaluator: Send + Sync {
    fn evaluate(
        &self,
        initiator: ToolInitiator<'_>,
        call: ToolCall<'_>,
    ) -> Result<ToolDecision, ToolPolicyUnavailable>;
}
