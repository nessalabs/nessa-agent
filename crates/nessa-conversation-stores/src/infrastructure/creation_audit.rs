//! Durable conversation-creation evidence, committed before creation is acknowledged.
use super::audit_diagnostics::{observe_io, unavailable};
use super::evidence_record::told_id;
use crate::application::{
    ConversationCreationAudit, ConversationCreationAuditRecord, ConversationCreationCause,
    ConversationError, ConversationFuture, ConversationOwnershipState,
};
use nessa_local_storage::{create_directory, open, sync_directory, OpenMode, PrivateTempFile};
use nessa_telemetry::{Fact, Run};
use serde_json::json;
use std::{
    io::{Read, Write},
    path::PathBuf,
};
use uuid::Uuid;

pub struct DurableConversationCreationAudit {
    directory: PathBuf,
}

impl DurableConversationCreationAudit {
    pub fn new(directory: PathBuf) -> Result<Self, ConversationError> {
        creation_io("create_directory", create_directory(&directory))?;
        Ok(Self { directory })
    }
}

impl ConversationCreationAudit for DurableConversationCreationAudit {
    fn record(&self, record: ConversationCreationAuditRecord) -> ConversationFuture<'_, ()> {
        let initial = record.cause == ConversationCreationCause::CallerRequested;
        let id = if initial {
            format!("conversation-created-{}", record.conversation_id)
        } else {
            Uuid::new_v4().to_string()
        };
        let value = json!({
            "recordId": id,
            "kind": "conversation_creation_acknowledged",
            "target": {
                "conversationId": record.conversation_id.to_string(),
                "organizationId": record.owner.organization().as_str(),
                "owner": super::audit_mapping::owner_value(&record.owner),
            },
            "transition": {
                "before": ownership(record.before),
                "after": ownership(record.after),
            },
            "cause": cause(record.cause),
            "initiator": {
                "principalId": record.initiator_principal_id.as_str(),
                "surfaceId": record.initiator_surface_id,
            },
            "correlationId": record.correlation_id,
            "requestedAtMs": record.requested_at_ms,
            "observedAtMs": record.observed_at_ms,
        });
        let directory = self.directory.clone();
        let fact = fact(&record);
        Box::pin(async move {
            let new = nessa_telemetry::blocking(move || {
                let _span = tracing::error_span!("creation_audit", record_id = %id).entered();
                let destination = directory.join(format!("{id}.json"));
                if initial {
                    match open(&destination, OpenMode::Read) {
                        Ok(mut file) => {
                            let mut bytes = Vec::new();
                            creation_io(
                                "read_existing",
                                Read::by_ref(&mut file).take(16_385).read_to_end(&mut bytes),
                            )?;
                            if bytes.len() > 16_384 {
                                return Err(failure("existing_record_size"));
                            }
                            let mut stored: serde_json::Value = serde_json::from_slice(&bytes)
                                .map_err(|_| failure("decode_existing"))?;
                            let mut expected = value.clone();
                            let _ = stored
                                .as_object_mut()
                                .and_then(|value| value.remove("observedAtMs"));
                            let _ = expected
                                .as_object_mut()
                                .and_then(|value| value.remove("observedAtMs"));
                            if stored != expected {
                                return Err(failure("existing_record_mismatch"));
                            }
                            creation_io("sync_directory", sync_directory(&directory))?;
                            return Ok(false);
                        }
                        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                        Err(error) => {
                            return creation_io("open_existing", Err(error)).map(|()| false)
                        }
                    }
                }
                let mut file = creation_io("create_temp", PrivateTempFile::new_in(&directory))?;
                serde_json::to_writer(file.as_file_mut(), &value).map_err(encoding_failure)?;
                creation_io("write_newline", file.as_file_mut().write_all(b"\n"))?;
                creation_io("sync_file", file.as_file().sync_all())?;
                creation_io("persist", file.persist(&destination))?;
                creation_io("sync_directory", sync_directory(&directory))?;
                Ok(true)
            })
            .await
            .map_err(|_| failure("worker"))??;
            if new {
                Run::here().raise(fact);
            }
            Ok(())
        })
    }
}

fn creation_io<T>(phase: &'static str, result: std::io::Result<T>) -> Result<T, ConversationError> {
    observe_io("creation", phase, result).map_err(|_| ConversationError::Audit)
}

fn failure(phase: &'static str) -> ConversationError {
    unavailable("creation", phase);
    ConversationError::Audit
}

fn encoding_failure(error: serde_json::Error) -> ConversationError {
    if error.is_io() {
        let _ = observe_io::<()>("creation", "write_record", Err(error.into()));
        ConversationError::Audit
    } else {
        failure("encode")
    }
}

fn fact(record: &ConversationCreationAuditRecord) -> Fact {
    let name = match record.cause {
        ConversationCreationCause::CallerRequested => "conversation.created",
        ConversationCreationCause::IdempotentReopen => "conversation.reopened",
    };
    Fact::new(name)
        .id("conversation", &record.conversation_id.to_string())
        .id("request", &told_id(&record.correlation_id))
}

fn ownership(value: ConversationOwnershipState) -> &'static str {
    match value {
        ConversationOwnershipState::Absent => "absent",
        ConversationOwnershipState::Owned => "owned",
        ConversationOwnershipState::Deleted => "deleted",
    }
}

fn cause(value: ConversationCreationCause) -> &'static str {
    match value {
        ConversationCreationCause::CallerRequested => "caller_requested",
        ConversationCreationCause::IdempotentReopen => "idempotent_reopen",
    }
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::ConversationOwnershipState;
    use nessa_auth::domain::{OrganizationId, PrincipalId};
    use nessa_protocol::conversation::domain::ConversationId;

    fn creation(observed_at_ms: u64) -> ConversationCreationAuditRecord {
        ConversationCreationAuditRecord {
            conversation_id: ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap(),
            owner: nessa_auth::domain::Owner::person(
                OrganizationId::new("org").unwrap(),
                PrincipalId::new("owner").unwrap(),
            ),
            before: ConversationOwnershipState::Absent,
            after: ConversationOwnershipState::Owned,
            cause: ConversationCreationCause::CallerRequested,
            initiator_principal_id: PrincipalId::new("owner").unwrap(),
            initiator_surface_id: "panel".into(),
            correlation_id: "create-1".into(),
            requested_at_ms: 100,
            observed_at_ms,
        }
    }

    #[tokio::test]
    async fn spec_devrun_010_a_conversation_is_told_as_made_once_and_as_opened_again_each_time() {
        let root = tempfile::tempdir().unwrap();
        let audit = DurableConversationCreationAudit::new(root.path().join("creation")).unwrap();
        let reopened = ConversationCreationAuditRecord {
            before: ConversationOwnershipState::Owned,
            cause: ConversationCreationCause::IdempotentReopen,
            correlation_id: "create-2".into(),
            ..creation(130)
        };

        let told = nessa_telemetry::testing::told_lines_in(async {
            audit.record(creation(110)).await.unwrap();
            audit.record(creation(120)).await.unwrap();
            audit.record(reopened).await.unwrap();
        })
        .await;

        let conversation = "conversation=00000000-0000-4000-8000-000000000001";
        assert_eq!(
            told,
            [
                format!("conversation.created {conversation} request=create-1"),
                format!("conversation.reopened {conversation} request=create-2"),
            ]
        );
    }

    #[tokio::test]
    async fn initial_creation_is_idempotent_but_conflicting_evidence_fails_closed() {
        let root = tempfile::tempdir().unwrap();
        let audit = DurableConversationCreationAudit::new(root.path().join("creation")).unwrap();

        audit.record(creation(110)).await.unwrap();
        audit.record(creation(120)).await.unwrap();

        assert_eq!(
            std::fs::read_dir(root.path().join("creation"))
                .unwrap()
                .count(),
            1
        );
        let mut conflict = creation(130);
        conflict.correlation_id = "different".into();
        assert!(matches!(
            audit.record(conflict).await,
            Err(ConversationError::Audit)
        ));
    }
}
