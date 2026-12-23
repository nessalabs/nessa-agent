//! Immutable ownership transition evidence using the existing durable audit writer.
use super::evidence_record::told_id;
use super::mode_audit::write_telling;
use crate::application::ConversationError;
use async_trait::async_trait;
use nessa_auth::application::ports::Clock;
use nessa_sdk::application::agent_execution::subagents::{OwnershipAudit, PortFailure};
use nessa_sdk::domain::agent_execution::subagents::{
    Initiator, OwnershipEvidence, OwnershipMeaning,
};
use nessa_telemetry::Fact;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{path::PathBuf, sync::Arc};

pub struct DurableOwnershipAudit {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
}
impl DurableOwnershipAudit {
    pub fn new(directory: PathBuf, clock: Arc<dyn Clock>) -> Result<Self, ConversationError> {
        nessa_local_storage::create_directory(&directory).map_err(|_| ConversationError::Audit)?;
        Ok(Self { directory, clock })
    }
}
#[async_trait]
impl OwnershipAudit for DurableOwnershipAudit {
    async fn record(&self, evidence: &OwnershipEvidence) -> Result<(), PortFailure> {
        let initiator = match &evidence.initiator {
            Initiator::Host(actor) => {
                json!({"kind":"host", "principalId":actor.principal_id(), "surfaceId":actor.surface_id(), "requestId":actor.request_id()})
            }
            Initiator::Runtime => json!({"kind":"runtime"}),
        };
        let mut value = json!({"kind":"owned_thread_transition", "parentLifetime":evidence.parent_lifetime.as_str(),
            "childLifetime":evidence.child_lifetime.as_ref().map(|id| id.as_str()),
            "closeOperation":evidence.close_operation.as_ref().map(|id| id.as_str()),
            "before":format!("{:?}", evidence.before), "after":format!("{:?}", evidence.after),
            "cause":evidence.cause.as_ref().map(|cause| format!("{cause:?}")),
            "closeDetail":evidence.close_detail.as_ref().map(|detail| format!("{detail:?}")), "initiator":initiator});
        let bytes = serde_json::to_vec(&value).map_err(|_| PortFailure::Rejected)?;
        let id = format!("ownership-{:x}", Sha256::digest(bytes));
        value["observedAtMs"] = json!(self.clock.unix_milliseconds());
        // A failed physical acknowledgement is uncertain; do not promise rollback.
        write_telling(self.directory.clone(), id, value, fact(evidence))
            .await
            .map_err(|_| PortFailure::Uncertain)
    }
}

fn fact(evidence: &OwnershipEvidence) -> Option<Fact> {
    let helper = evidence.child_lifetime.as_ref()?;
    let name = match evidence.after {
        OwnershipMeaning::Reserved => "helper.requested",
        OwnershipMeaning::Prepared => "helper.prepared",
        OwnershipMeaning::Attached => "helper.agent_started",
        OwnershipMeaning::Ready => "helper.ready",
        OwnershipMeaning::TaskAdmitted => "helper.task_given",
        OwnershipMeaning::Unconfirmed => "helper.unconfirmed",
        OwnershipMeaning::Draining => "helper.stopping",
        OwnershipMeaning::Ended => "helper.ended_without_task",
        OwnershipMeaning::StartupFailed => "helper.start_failed",
        OwnershipMeaning::Submitted
        | OwnershipMeaning::Suppressed
        | OwnershipMeaning::Absent
        | OwnershipMeaning::Open
        | OwnershipMeaning::Closing
        | OwnershipMeaning::Closed => return None,
    };
    let fact = Fact::new(name).id("helper", &told_id(helper.as_str()));
    Some(fact.id("parent", &told_id(evidence.parent_lifetime.as_str())))
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../tests/conversation/ownership_audit.rs"]
mod tests;
