use super::{ConversationCaller, ConversationFuture};
use nessa_conversation_core::ConversationId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScreenUseOutcome {
    Requested,
    Done,
    Refused { code: String },
    Unconfirmed { code: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScreenUseAuditRecord {
    pub operation_id: String,
    pub caller: ConversationCaller,
    pub source: ConversationId,
    pub execution: String,
    pub call: String,
    pub app: String,
    pub action: &'static str,
    pub letters: usize,
    pub outcome: ScreenUseOutcome,
}

pub trait ScreenUseAudit: Send + Sync {
    fn record(&self, record: ScreenUseAuditRecord) -> ConversationFuture<'_, ()>;
}
