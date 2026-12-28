use super::ConversationFuture;
use nessa_conversation_core::ConversationId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangesAuditRecord {
    pub conversation: ConversationId,
    pub action: &'static str,
    pub organization: String,
    pub principal: String,
    pub surface: String,
    pub action_id: String,
    pub allowed: bool,
    pub policies: Vec<String>,
    pub reason: Option<String>,
}

pub trait ChangesAudit: Send + Sync {
    fn record(&self, record: ChangesAuditRecord) -> ConversationFuture<'_, ()>;
}
