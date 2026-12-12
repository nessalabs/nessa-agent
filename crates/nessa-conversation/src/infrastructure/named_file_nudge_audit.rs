//! Durable evidence of each named-file nudge decision
//! (`application/service/named_file_nudge.rs`).
//!
//! ```text
//!   nudge decides ──record──▶ this adapter ──▶ <root>/named-file-nudges/<name>.json
//!                                                   one file per settled chain,
//!                                                   private, named from a digest
//! ```
//!
//! One record per conversation and settled chain, committed once: the
//! observer may give a chain twice, and the second decision must say the
//! same thing or the commit fails closed. The record is the outcome: `queued`
//! is committed only after the submission's receipt, beside the turn-origin
//! record (kind `nudge`, cause `named_file`) the submission writes. The
//! gateway is the initiator; the person the chain acted for is `onBehalfOf`.
use super::evidence_record::{commit_evidence, digest_of};
use crate::application::{
    ConversationError, ConversationFuture, NamedFileNudgeAudit, NamedFileNudgeAuditRecord,
    NAMED_FILE_NUDGE_SURFACE,
};
use nessa_local_storage::create_directory;
use nessa_protocol::conversation::domain::ConversationId;
use serde_json::{json, Value};
use std::path::PathBuf;

/// Most bytes one stored record may be before it is treated as damaged: four
/// names of at most 512 bytes each, two identities, and the envelope.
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

/// The record's name for one chain of one conversation.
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
        commit_evidence(self.directory.clone(), id, value, MAX_RECORD_BYTES)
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
            tokio::task::spawn_blocking(move || destination.try_exists())
                .await
                .map_err(|_| ConversationError::Audit)?
                .map_err(|_| ConversationError::Audit)
        })
    }
}

/// The record as it is stored.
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
        "because": record.because,
        "initiator": { "kind": "gateway", "surfaceId": NAMED_FILE_NUDGE_SURFACE },
        "onBehalfOf": {
            "principalId": record.on_behalf_of_principal_id.as_str(),
            "surfaceId": record.on_behalf_of_surface_id,
        },
        "observedAtMs": record.observed_at_ms,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::NamedFileNudgeDecision;
    use nessa_auth::domain::{OrganizationId, PrincipalId};
    use nessa_protocol::conversation::domain::ConversationId;

    fn record(decision: NamedFileNudgeDecision, at: u64) -> NamedFileNudgeAuditRecord {
        NamedFileNudgeAuditRecord {
            conversation_id: ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap(),
            organization_id: OrganizationId::new("organization").unwrap(),
            settled_execution: "turn/../1".into(),
            decision,
            names: vec!["report.md".into()],
            because: None,
            on_behalf_of_principal_id: PrincipalId::new("owner").unwrap(),
            on_behalf_of_surface_id: "credential-1".into(),
            observed_at_ms: at,
        }
    }

    #[tokio::test]
    async fn one_decision_per_chain_is_kept_and_a_contradiction_fails_closed() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("named-file-nudges");
        let audit = DurableNamedFileNudgeAudit::new(directory.clone()).unwrap();
        let first = record(NamedFileNudgeDecision::Queued, 5);
        assert!(!audit
            .decided(&first.conversation_id, &first.settled_execution)
            .await
            .unwrap());
        audit.record(first.clone()).await.unwrap();
        // The first decision is the chain's: a later look finds it.
        assert!(audit
            .decided(&first.conversation_id, &first.settled_execution)
            .await
            .unwrap());
        assert!(!audit
            .decided(&first.conversation_id, "another-turn")
            .await
            .unwrap());
        // The observer gave the chain again: the same decision agrees.
        audit
            .record(record(NamedFileNudgeDecision::Queued, 9))
            .await
            .unwrap();
        // Another decision for the same chain contradicts it.
        assert!(audit
            .record(record(NamedFileNudgeDecision::PersonSpoke, 9))
            .await
            .is_err());
        let entries: Vec<_> = std::fs::read_dir(&directory).unwrap().collect();
        assert_eq!(entries.len(), 1);
        let path = entries[0].as_ref().unwrap().path();
        let stored: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(stored["decision"], "queued");
        assert_eq!(stored["cause"], "named_file");
        assert_eq!(stored["names"], json!(["report.md"]));
        assert_eq!(stored["target"]["settledExecutionId"], "turn/../1");
        assert_eq!(stored["observedAtMs"], 5);
        assert_eq!(stored["initiator"]["kind"], "gateway");
        assert_eq!(stored["onBehalfOf"]["principalId"], "owner");
        // The caller's identities never name a file.
        assert!(!path.to_string_lossy().contains(".."));
    }
}
