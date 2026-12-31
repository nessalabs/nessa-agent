use super::evidence_record::told_id;
use crate::{
    application::{
        ConversationDeletionAudit, ConversationDeletionAuditRecord, ConversationDeletionCause,
        ConversationError, ConversationFuture, ConversationOwnershipState,
    },
    domain::ProviderSessionErasure,
};
use nessa_auth_ports::application::ports::Clock;
use nessa_conversation_core::ConversationId;
use nessa_local_storage::{
    create_directory, open, publish_json_line_unsynced, sync_directory, OpenMode, PublishOutcome,
};
use nessa_telemetry::{Fact, Run};
use serde::Deserialize;
use serde_json::json;
use std::{
    io::Read,
    path::{Path, PathBuf},
    sync::Arc,
};

pub struct DurableConversationDeletionAudit {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
}

impl DurableConversationDeletionAudit {
    pub fn new(directory: PathBuf, clock: Arc<dyn Clock>) -> Result<Self, ConversationError> {
        create_directory(&directory).map_err(|_| ConversationError::Audit)?;
        Ok(Self { directory, clock })
    }

    pub fn asked_by(
        &self,
        chat: &ConversationId,
    ) -> Result<Option<DeletionAsk>, ConversationError> {
        let path = self.directory.join(format!("{}.json", record_id(chat)));
        let Some(stored) = read_stored(&path)? else {
            return Ok(None);
        };
        serde_json::from_value(stored)
            .map(Some)
            .map_err(|_| ConversationError::Audit)
    }
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeletionAsk {
    pub initiator: DeletionInitiator,
    pub correlation_id: String,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeletionInitiator {
    pub principal_id: String,
}

fn record_id(chat: &ConversationId) -> String {
    format!("conversation-deleted-{chat}")
}

impl ConversationDeletionAudit for DurableConversationDeletionAudit {
    fn record(&self, record: ConversationDeletionAuditRecord) -> ConversationFuture<'_, ()> {
        let id = record_id(&record.conversation_id);
        let value = json!({
            "recordId": id,
            "kind": "conversation_deleted",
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
            "providerSessionId": record.provider_session_id.as_ref().map(|session| session.as_str()),
            "providerErasure": provider_erasure(record.provider_erasure),
            "requestedAtMs": record.requested_at_ms,
            "observedAtMs": self.clock.unix_milliseconds(),
        });
        let directory = self.directory.clone();
        let fact = Fact::new("conversation.deleted")
            .id("conversation", &record.conversation_id.to_string())
            .word("agentSession", provider_erasure(record.provider_erasure))
            .id("request", &told_id(&record.correlation_id));
        Box::pin(async move {
            let new = nessa_telemetry::blocking(move || {
                let destination = directory.join(format!("{id}.json"));
                if matches_stored(&destination, &id, &value)? {
                    sync_directory(&directory).map_err(|_| ConversationError::Audit)?;
                    return Ok(false);
                }
                let new = match publish_json_line_unsynced(&directory, &destination, &value)
                    .map_err(|_| ConversationError::Audit)?
                {
                    PublishOutcome::Published => true,
                    PublishOutcome::AlreadyExists => {
                        if !matches_stored(&destination, &id, &value)? {
                            return Err(ConversationError::Audit);
                        }
                        false
                    }
                };
                sync_directory(&directory).map_err(|_| ConversationError::Audit)?;
                Ok(new)
            })
            .await
            .map_err(|_| ConversationError::Audit)??;
            if new {
                Run::here().raise(fact);
            }
            Ok(())
        })
    }
}

fn read_stored(destination: &Path) -> Result<Option<serde_json::Value>, ConversationError> {
    let mut file = match open(destination, OpenMode::Read) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(ConversationError::Audit),
    };
    let mut bytes = Vec::new();
    Read::by_ref(&mut file)
        .take(16_385)
        .read_to_end(&mut bytes)
        .map_err(|_| ConversationError::Audit)?;
    if bytes.len() > 16_384 {
        return Err(ConversationError::Audit);
    }
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|_| ConversationError::Audit)
}

fn matches_stored(
    destination: &Path,
    id: &str,
    value: &serde_json::Value,
) -> Result<bool, ConversationError> {
    let Some(mut stored) = read_stored(destination)? else {
        return Ok(false);
    };
    let mut expected = value.clone();
    for document in [&mut stored, &mut expected] {
        if let Some(fields) = document.as_object_mut() {
            fields.remove("observedAtMs");
        }
    }
    if stored != expected {
        tracing::error!(
            record = %id,
            "a deletion record contradicts the one already stored"
        );
        return Err(ConversationError::Audit);
    }
    Ok(true)
}

fn ownership(value: ConversationOwnershipState) -> &'static str {
    match value {
        ConversationOwnershipState::Absent => "absent",
        ConversationOwnershipState::Owned => "owned",
        ConversationOwnershipState::Deleted => "deleted",
    }
}

fn provider_erasure(value: ProviderSessionErasure) -> &'static str {
    match value {
        ProviderSessionErasure::NoProviderSession => "no_provider_session",
        ProviderSessionErasure::SessionUnknown => "session_unknown",
        ProviderSessionErasure::Deleted => "deleted",
        ProviderSessionErasure::Archived => "archived",
        ProviderSessionErasure::Acknowledged => "acknowledged",
        ProviderSessionErasure::NotListed => "not_listed",
        ProviderSessionErasure::NotSupported => "not_supported",
        ProviderSessionErasure::NoHandler => "no_handler",
    }
}

fn cause(value: ConversationDeletionCause) -> &'static str {
    match value {
        ConversationDeletionCause::CallerRequested => "caller_requested",
    }
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../tests/conversation/deletion_audit.rs"]
mod tests;
