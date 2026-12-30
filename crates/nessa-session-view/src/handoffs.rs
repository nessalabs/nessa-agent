use super::view::{is_zero, ConversationAgentSource};
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationHandoff {
    pub handoff_id: String,
    pub kind: ConversationHandoffKind,
    pub at_ms: u64,
    #[serde(rename = "afterTurnId", skip_serializing_if = "Option::is_none")]
    pub after_execution_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<ConversationHandoffAgent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<ConversationHandoffAgent>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub turns: Vec<ConversationCarriedTurn>,
    #[serde(skip_serializing_if = "is_zero")]
    pub omitted_turns: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationHandoffKind {
    Switch,
    Restart,
    Fork,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationHandoffAgent {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    pub model: String,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationCarriedTurn {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<ConversationAgentSource>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plugin: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply: Option<String>,
}
