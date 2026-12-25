//! Immutable, acknowledged records of each person's changes decision.
use super::mode_audit::write_telling;
use crate::application::{ChangesAudit, ChangesAuditRecord, ConversationError, ConversationFuture};
use nessa_auth::application::ports::Clock;
use nessa_local_storage::create_directory;
use nessa_telemetry::Fact;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{path::PathBuf, sync::Arc};

pub struct DurableChangesAudit {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
}

impl DurableChangesAudit {
    pub fn new(directory: PathBuf, clock: Arc<dyn Clock>) -> Result<Self, ConversationError> {
        create_directory(&directory).map_err(|_| ConversationError::Audit)?;
        Ok(Self { directory, clock })
    }
}

impl ChangesAudit for DurableChangesAudit {
    fn record(&self, record: ChangesAuditRecord) -> ConversationFuture<'_, ()> {
        let fact = fact(&record);
        let key = serde_json::to_vec(&(
            record.conversation.to_string(),
            record.action,
            &record.organization,
            &record.principal,
            &record.surface,
            &record.action_id,
        ))
        .expect("strings serialize");
        let id = format!("changes-{:x}", Sha256::digest(key));
        let value = json!({
            "recordId": id, "kind": "changes_decision",
            "conversationId": record.conversation.to_string(),
            "action": record.action,
            "initiator": {
                "organizationId": record.organization,
                "principalId": record.principal,
                "surfaceId": record.surface,
                "actionId": record.action_id,
            },
            "decision": { "allowed": record.allowed, "policies": record.policies, "reason": record.reason },
            "observedAtMs": self.clock.unix_milliseconds(),
        });
        Box::pin(write_telling(self.directory.clone(), id, value, fact))
    }
}

fn fact(record: &ChangesAuditRecord) -> Option<Fact> {
    let name = match (record.action, record.allowed) {
        ("changes.guide_write", true) => "changes.guide_write_allowed",
        ("changes.guide_write", false) => "changes.guide_write_refused",
        (_, true) => return None,
        (_, false) => "changes.read_refused",
    };
    let fact = Fact::new(name).id("conversation", &record.conversation.to_string());
    Some(fact.id_some("cause", record.reason.as_deref()))
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../tests/conversation/changes_audit.rs"]
mod tests;
