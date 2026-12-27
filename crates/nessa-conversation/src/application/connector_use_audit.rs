use super::ConversationFuture;
use nessa_conversation_core::ConversationId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnectorUseAuditRecord {
    pub conversation: ConversationId,
    pub organization: String,
    pub connector: String,
    pub host: Option<String>,
    pub method: String,
    pub execution: Option<String>,
    pub principal: Option<String>,
    pub owner_initiated: bool,
    pub allowed: bool,
    pub undecided: bool,
    pub policies: Vec<String>,
    pub reason: Option<String>,
}

pub trait ConnectorUseAudit: Send + Sync {
    fn record(&self, record: ConnectorUseAuditRecord) -> ConversationFuture<'_, ()>;
}
