//! Durable evidence of each decision on a tool call of a turn a Drive grant
//! or a share started: one immutable file per conversation, call, tool and
//! outcome.
use super::evidence_record::told_id;
use super::mode_audit::write_telling;
use crate::application::{
    ConversationError, ConversationFuture, DriveAuthority, DriveToolAudit, DriveToolAuditRecord,
};
use nessa_auth::application::ports::Clock;
use nessa_local_storage::create_directory;
use nessa_telemetry::Fact;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{path::PathBuf, sync::Arc};

pub struct DurableDriveToolAudit {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
}
impl DurableDriveToolAudit {
    pub fn new(directory: PathBuf, clock: Arc<dyn Clock>) -> Result<Self, ConversationError> {
        create_directory(&directory).map_err(|_| ConversationError::Audit)?;
        Ok(Self { directory, clock })
    }
}
impl DriveToolAudit for DurableDriveToolAudit {
    fn record(&self, record: DriveToolAuditRecord) -> ConversationFuture<'_, ()> {
        let fact = fact(&record);
        let outcome = if record.allowed { "allowed" } else { "refused" };
        let correlation = format!(
            "{}:{}:{}:{outcome}",
            record.conversation_id, record.call, record.tool
        );
        let digest = Sha256::digest(correlation.as_bytes());
        let id = format!("drive-tool-{digest:x}");
        let value = json!({
            "recordId": id,
            "kind": "drive_tool_decision",
            "target": {
                "conversationId": record.conversation_id.to_string(),
                "turn": record.turn,
                "call": record.call,
                "tool": record.tool,
            },
            "decision": {
                "outcome": outcome,
                "rules": record.rules,
                "reason": record.reason,
            },
            "cause": "tool_call",
            "initiator": match &record.authority {
                DriveAuthority::Grant { grant, revision } => json!({
                    "kind": "grant",
                    "grant": grant,
                    "policyRevision": revision,
                    "principalId": record.initiator_principal_id,
                    "surfaceId": record.initiator_surface_id,
                }),
                DriveAuthority::Share => json!({
                    "kind": "share",
                    "principalId": record.initiator_principal_id,
                    "surfaceId": record.initiator_surface_id,
                }),
            },
            // When the adapter observed the decision for durable delivery.
            "observedAtMs": self.clock.unix_milliseconds(),
        });
        Box::pin(write_telling(self.directory.clone(), id, value, fact))
    }
}

fn fact(record: &DriveToolAuditRecord) -> Fact {
    let name = match record.allowed {
        true => "guest_tool.allowed",
        false => "guest_tool.refused",
    };
    let turn = record.turn.as_deref().map(told_id);
    Fact::new(name)
        .id("conversation", &record.conversation_id.to_string())
        .id_some("turn", turn.as_deref())
        .word(
            "by",
            match record.authority {
                DriveAuthority::Grant { .. } => "grant",
                DriveAuthority::Share => "share",
            },
        )
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../tests/conversation/drive_tool_audit.rs"]
mod tests;
