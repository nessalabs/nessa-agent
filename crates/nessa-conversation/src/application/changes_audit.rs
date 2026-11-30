//! The evidence of each person's `changes.*` policy decision, acknowledged
//! before the answer is served or a guide is stored.
use super::ConversationFuture;
use nessa_protocol::conversation::domain::ConversationId;

/// One `changes.read` or `changes.guide_write` decision for a person.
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

/// Persist a changes decision before its effect.
pub trait ChangesAudit: Send + Sync {
    fn record(&self, record: ChangesAuditRecord) -> ConversationFuture<'_, ()>;
}
