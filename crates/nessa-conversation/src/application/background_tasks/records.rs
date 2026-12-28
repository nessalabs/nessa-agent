use super::super::ConversationCaller;
use crate::domain::{BackgroundCommand, BackgroundTaskId};
use nessa_conversation_core::ConversationId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackgroundSource {
    pub conversation: ConversationId,
    pub execution: String,
    pub tool_call: String,
    pub caller: ConversationCaller,
    pub workspace: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackgroundRecord {
    pub id: BackgroundTaskId,
    pub source: BackgroundSource,
    pub command: BackgroundCommand,
    pub lifecycle: crate::domain::TaskLifecycle,
}

impl BackgroundRecord {
    pub fn continuation_id(&self) -> String {
        format!("background-{}", self.id.as_str())
    }
}
