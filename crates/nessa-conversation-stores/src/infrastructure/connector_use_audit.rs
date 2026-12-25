//! Immutable, acknowledged `connector.use` decisions, one record a decision.
//! Durability is `write_once`'s: synced file, then synced directory, before
//! the decision is answered.
use super::evidence_record::told_id;
use super::mode_audit::write_telling;
use crate::application::{
    ConnectorUseAudit, ConnectorUseAuditRecord, ConversationError, ConversationFuture,
};
use nessa_auth::application::ports::Clock;
use nessa_local_storage::create_directory;
use nessa_telemetry::Fact;
use serde_json::json;
use std::{path::PathBuf, sync::Arc};

pub struct DurableConnectorUseAudit {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
}

impl DurableConnectorUseAudit {
    pub fn new(directory: PathBuf, clock: Arc<dyn Clock>) -> Result<Self, ConversationError> {
        create_directory(&directory).map_err(|_| ConversationError::Audit)?;
        Ok(Self { directory, clock })
    }
}

impl ConnectorUseAudit for DurableConnectorUseAudit {
    fn record(&self, record: ConnectorUseAuditRecord) -> ConversationFuture<'_, ()> {
        let refused = (!record.allowed).then(|| refused(&record));
        let id = format!("connector-use-{}", uuid::Uuid::new_v4());
        let value = json!({
            "recordId": id, "kind": "connector_use_decision",
            "conversationId": record.conversation.to_string(),
            "organizationId": record.organization,
            "connectorId": record.connector,
            "host": record.host,
            "method": record.method,
            "executionId": record.execution,
            "initiator": { "principalId": record.principal, "ownerInitiated": record.owner_initiated },
            "decision": { "allowed": record.allowed, "policies": record.policies, "reason": record.reason },
            "observedAtMs": self.clock.unix_milliseconds(),
        });
        Box::pin(write_telling(self.directory.clone(), id, value, refused))
    }
}

fn refused(record: &ConnectorUseAuditRecord) -> Fact {
    let turn = record.execution.as_deref().map(told_id);
    let name = match record.undecided {
        true => "connector.use_not_decided",
        false => "connector.use_refused",
    };
    Fact::new(name)
        .id("conversation", &record.conversation.to_string())
        .id_some("turn", turn.as_deref())
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../tests/conversation/connector_use_audit.rs"]
mod tests;
