use super::evidence_record::{commit_telling, digest_of, told_id};
use crate::application::{
    ConversationError, ConversationFuture, NamedFileNudgeAudit, NamedFileNudgeAuditRecord,
    NAMED_FILE_NUDGE_SURFACE,
};
use nessa_conversation_core::ConversationId;
use nessa_local_storage::create_directory;
use nessa_telemetry::Fact;
use serde_json::{json, Value};
use std::path::PathBuf;

const MAX_RECORD_BYTES: usize = 16_384;

pub struct DurableNamedFileNudgeAudit {
    directory: PathBuf,
}

impl DurableNamedFileNudgeAudit {
    pub fn new(directory: PathBuf) -> Result<Self, ConversationError> {
        create_directory(&directory).map_err(|_| ConversationError::Audit)?;
        Ok(Self { directory })
    }
}

fn record_id(conversation: &ConversationId, settled: &str) -> String {
    format!(
        "named-file-nudge-{conversation}-{}",
        digest_of(settled.as_bytes())
    )
}

impl NamedFileNudgeAudit for DurableNamedFileNudgeAudit {
    fn record(&self, record: NamedFileNudgeAuditRecord) -> ConversationFuture<'_, ()> {
        let id = record_id(&record.conversation_id, &record.settled_execution);
        let value = record_value(&id, &record);
        let fact = Fact::new("conversation.file_reminder_decided")
            .word("outcome", record.decision.name())
            .id("conversation", &record.conversation_id.to_string())
            .id("turn", &told_id(&record.settled_execution));
        commit_telling(self.directory.clone(), id, value, MAX_RECORD_BYTES, fact)
    }

    fn decided(
        &self,
        conversation: &ConversationId,
        settled: &str,
    ) -> ConversationFuture<'_, bool> {
        let destination = self
            .directory
            .join(format!("{}.json", record_id(conversation, settled)));
        Box::pin(async move {
            nessa_telemetry::blocking(move || destination.try_exists())
                .await
                .map_err(|_| ConversationError::Audit)?
                .map_err(|_| ConversationError::Audit)
        })
    }
}

fn record_value(id: &str, record: &NamedFileNudgeAuditRecord) -> Value {
    json!({
        "recordId": id,
        "kind": "named_file_nudge",
        "target": {
            "conversationId": record.conversation_id.to_string(),
            "organizationId": record.organization_id.as_str(),
            "settledExecutionId": record.settled_execution,
        },
        "decision": record.decision.name(),
        "cause": "named_file",
        "names": record.names,
        "found": record.found.iter().map(|each| each.name()).collect::<Vec<_>>(),
        "because": record.because,
        "initiator": { "kind": "gateway", "surfaceId": NAMED_FILE_NUDGE_SURFACE },
        "onBehalfOf": {
            "principalId": record.on_behalf_of_principal_id.as_str(),
            "surfaceId": record.on_behalf_of_surface_id,
        },
        "observedAtMs": record.observed_at_ms,
    })
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../tests/conversation/named_file_nudge_audit.rs"]
mod tests;
