//! Immutable, acknowledged source/target admission records for agent tools.
use super::evidence_record::told_id;
use super::mode_audit::write_telling;
use crate::application::{
    AgentToolAudit, AgentToolAuditRecord, ConversationError, ConversationFuture,
};
use nessa_auth::application::ports::Clock;
use nessa_local_storage::create_directory;
use nessa_telemetry::Fact;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{path::PathBuf, sync::Arc};

pub struct DurableAgentToolAudit {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
}
impl DurableAgentToolAudit {
    pub fn new(directory: PathBuf, clock: Arc<dyn Clock>) -> Result<Self, ConversationError> {
        create_directory(&directory).map_err(|_| ConversationError::Audit)?;
        Ok(Self { directory, clock })
    }
}
impl AgentToolAudit for DurableAgentToolAudit {
    fn record(&self, record: AgentToolAuditRecord) -> ConversationFuture<'_, ()> {
        let fact = fact(&record);
        let key = serde_json::to_vec(&(record.source.to_string(), &record.call, &record.tool))
            .expect("strings serialize");
        let id = format!("agent-tool-{:x}", Sha256::digest(key));
        let value = json!({
            "recordId": id, "kind": "agent_tool_decision",
            "source": { "conversationId": record.source.to_string(), "executionId": record.execution, "leaseId": record.lease },
            "target": record.target.map(|id| id.to_string()),
            "call": record.call, "requestId": record.request, "commandId": record.command, "tool": record.tool,
            "initiator": { "principalId": record.principal, "surfaceId": record.surface, "ownerInitiated": record.owner_initiated },
            "decision": { "allowed": record.allowed, "policies": record.policies, "reason": record.reason },
            "observedAtMs": self.clock.unix_milliseconds(),
        });
        Box::pin(write_telling(self.directory.clone(), id, value, fact))
    }
}

fn fact(record: &AgentToolAuditRecord) -> Fact {
    let name = match record.allowed {
        true => "agent_tool.allowed",
        false => "agent_tool.refused",
    };
    let target = record.target.as_ref().map(ToString::to_string);
    Fact::new(name)
        .id("conversation", &record.source.to_string())
        .id("turn", &told_id(&record.execution))
        .id("tool", &record.tool)
        .id_some("target", target.as_deref())
        .id_some("cause", record.reason.as_deref())
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../tests/conversation/agent_tool_audit.rs"]
mod tests;
