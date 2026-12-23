//! Evidence of each `connector.use` decision: which turn, in which chat,
//! asked to reach which team connector, and what Cedar answered.
use super::ConversationFuture;
use nessa_conversation_core::ConversationId;

/// One `connector.use` decision, allowed or refused, before the request it
/// decided is sent or answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnectorUseAuditRecord {
    pub conversation: ConversationId,
    pub organization: String,
    /// The connector decided on; empty when none was found for `host`.
    pub connector: String,
    /// The git host a credential was asked for.
    pub host: Option<String>,
    /// The MCP method the request names.
    pub method: String,
    /// The running turn, when one was found.
    pub execution: Option<String>,
    /// Who the turn acts for, when a turn was found.
    pub principal: Option<String>,
    pub owner_initiated: bool,
    pub allowed: bool,
    pub undecided: bool,
    pub policies: Vec<String>,
    pub reason: Option<String>,
}

/// Holds each decision durably before the request goes on: an answer that
/// is not recorded is not given.
pub trait ConnectorUseAudit: Send + Sync {
    fn record(&self, record: ConnectorUseAuditRecord) -> ConversationFuture<'_, ()>;
}
