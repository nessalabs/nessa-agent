//! Full semantic checkpoint mapping reuses storage field codecs and the shared validator.
use super::{
    artifacts::{WireArtifact, WireArtifactFile},
    handoffs::WireHandoff,
    leases::SavedLease,
    notes::WireNote,
    queue_order::QueueEvent,
    records::{CancellationContext, Event, Metadata, Provider},
    scheduling::SchedulingEvent,
    tools::corrupt,
};
use crate::application::agent_execution::executions::ExecutionEvent;
#[cfg(test)]
use crate::application::agent_execution::{
    executions::{ExecutionRequest, SubmissionMode},
    permissions::ActionContext,
    providers::ProviderIdentity,
    sessions::{ProviderContext, SubmissionAcknowledgement},
};
#[cfg(test)]
use crate::domain::agent_execution::{
    executions::{ExecutionId, Initiation},
    prompts::{PromptText, UserMessage},
};
use crate::{
    application::agent_execution::sessions::{
        ArtifactId, InvocationRecord, InvocationSchedulingEvent, QueueHistoryRecord,
        SessionSnapshot, StorageError,
    },
    domain::agent_execution::sessions::SessionId,
};
use serde::{ser::SerializeSeq, Deserialize, Serialize, Serializer};

#[derive(Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct Snapshot {
    value: SnapshotCodec<Vec<Invocation>, Vec<QueueEvent>>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SnapshotCodec<I, Q> {
    id: String,
    provider: Provider,
    context: Option<super::context::Context>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    model_change: Option<super::semantic::SavedModelChange>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    current_configuration: Option<super::semantic::SavedConfigurationChange>,
    invocations: I,
    queue_history: Q,
    /// Absent before any lease was recorded, so a checkpoint without one is
    /// written exactly as before leases existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lease: Option<SavedLease>,
    /// Absent before any artifact was recorded, so a checkpoint without one
    /// is written exactly as before artifacts existed, and one written before
    /// then reads back with none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    artifacts: Vec<WireArtifact>,
    /// Absent while no note was left, as artifacts are.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    notes: Vec<WireNote>,
    /// Absent while the conversation was never forked or switched.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    handoffs: Vec<WireHandoff>,
    /// Absent before the agent recorded a plan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    plan: Option<super::plans::WirePlan>,
    /// Absent while no plan was replaced by another turn's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    earlier_plans: Vec<super::plans::WirePlan>,
    /// Absent before a host recorded why a turn ended.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    turn_outcomes: Vec<super::turn_outcomes::WireTurnOutcome>,
    /// Absent while no removed file still owes a release.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    unreleased: Vec<WireArtifactFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    comments_owed: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    receipts: Vec<super::artifacts::WireReceipt>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Invocation<S = Vec<SchedulingEvent>, E = Vec<Event>> {
    metadata: Metadata,
    scheduling: S,
    events: E,
}
pub(crate) struct SnapshotRef<'a>(pub &'a SessionSnapshot);
impl Serialize for SnapshotRef<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let value = self.0;
        SnapshotCodec {
            id: value.id.as_str().to_owned(),
            model_change: value.model_change.as_ref().map(Into::into),
            current_configuration: value.current_configuration.as_ref().map(Into::into),
            provider: Provider {
                name: value.provider.name().into(),
                model_id: value.provider.model_id().into(),
                context: value.provider.context().into(),
            },
            context: super::context::encode(&value.provider_context),
            invocations: InvocationList(&value.invocations),
            queue_history: QueueList(&value.queue_history),
            lease: value.lease.as_ref().map(SavedLease::from),
            artifacts: value.artifacts.iter().map(WireArtifact::from).collect(),
            notes: value.notes.iter().map(WireNote::from).collect(),
            handoffs: value.handoffs.iter().map(WireHandoff::from).collect(),
            plan: value.plan.as_ref().map(super::plans::WirePlan::from),
            earlier_plans: value
                .earlier_plans
                .iter()
                .map(super::plans::WirePlan::from)
                .collect(),
            turn_outcomes: value
                .turn_outcomes
                .iter()
                .map(super::turn_outcomes::WireTurnOutcome::from)
                .collect(),
            unreleased: value
                .unreleased
                .iter()
                .map(WireArtifactFile::from)
                .collect(),
            comments_owed: value
                .comments_owed
                .iter()
                .map(ToString::to_string)
                .collect(),
            receipts: value
                .receipts
                .iter()
                .map(super::artifacts::WireReceipt::from)
                .collect(),
        }
        .serialize(serializer)
    }
}
struct InvocationList<'a>(&'a [InvocationRecord]);
impl Serialize for InvocationList<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
        for record in self.0 {
            seq.serialize_element(&Invocation {
                metadata: Metadata::from(record),
                scheduling: SchedulingList(&record.scheduling),
                events: EventList(&record.events),
            })?;
        }
        seq.end()
    }
}
struct SchedulingList<'a>(&'a [InvocationSchedulingEvent]);
impl Serialize for SchedulingList<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
        for event in self.0 {
            seq.serialize_element(&SchedulingEvent::from(event.clone()))?;
        }
        seq.end()
    }
}
struct EventList<'a>(&'a [ExecutionEvent]);
impl Serialize for EventList<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
        for event in self.0 {
            seq.serialize_element(&Event::from(event))?;
        }
        seq.end()
    }
}
struct QueueList<'a>(&'a [QueueHistoryRecord]);
impl Serialize for QueueList<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
        for event in self.0 {
            seq.serialize_element(&QueueEvent::from(event))?;
        }
        seq.end()
    }
}

impl Snapshot {
    pub(crate) fn decode(self) -> Result<SessionSnapshot, StorageError> {
        let value = self.value;
        let context = super::context::decode(value.context)?;
        let mut invocations = Vec::with_capacity(value.invocations.len());
        for saved in value.invocations {
            let mut record = saved.metadata.decode()?;
            record.scheduling = saved
                .scheduling
                .into_iter()
                .map(SchedulingEvent::decode)
                .collect::<Result<_, _>>()?;
            for event in saved.events {
                if context.recorded().is_none() {
                    return Err(corrupt("checkpoint observation has no provider context"));
                }
                record.events.push(event.decode(
                    CancellationContext::Checkpoint,
                    &record.request.execution_id,
                )?);
            }
            invocations.push(record);
        }
        let snapshot = SessionSnapshot {
            model_change: value
                .model_change
                .map(super::semantic::SavedModelChange::decode)
                .transpose()?,
            current_configuration: value
                .current_configuration
                .map(super::semantic::SavedConfigurationChange::decode)
                .transpose()?,
            id: SessionId::new(value.id).map_err(corrupt)?,
            provider: value.provider.decode()?,
            provider_context: context,
            invocations,
            queue_history: value
                .queue_history
                .into_iter()
                .map(QueueEvent::decode)
                .collect::<Result<_, _>>()?,
            lease: value.lease.map(SavedLease::decode).transpose()?,
            artifacts: value
                .artifacts
                .into_iter()
                .map(WireArtifact::decode)
                .collect::<Result<_, _>>()?,
            notes: value
                .notes
                .into_iter()
                .map(WireNote::decode)
                .collect::<Result<_, _>>()?,
            handoffs: value
                .handoffs
                .into_iter()
                .map(WireHandoff::decode)
                .collect::<Result<_, _>>()?,
            plan: value.plan.map(super::plans::WirePlan::decode).transpose()?,
            earlier_plans: value
                .earlier_plans
                .into_iter()
                .map(super::plans::WirePlan::decode)
                .collect::<Result<_, _>>()?,
            turn_outcomes: value
                .turn_outcomes
                .into_iter()
                .map(super::turn_outcomes::WireTurnOutcome::decode)
                .collect::<Result<_, _>>()?,
            unreleased: value
                .unreleased
                .into_iter()
                .map(WireArtifactFile::decode)
                .collect::<Result<_, _>>()?,
            comments_owed: value
                .comments_owed
                .iter()
                .map(|id| ArtifactId::parse(id).map_err(corrupt))
                .collect::<Result<_, _>>()?,
            receipts: value
                .receipts
                .into_iter()
                .map(super::artifacts::WireReceipt::decode)
                .collect::<Result<_, _>>()?,
        };
        super::validate(&snapshot)?;
        Ok(snapshot)
    }
}

#[cfg(test)]
pub(crate) fn history_fixture(count: usize) -> SessionSnapshot {
    let invocations = (0..count)
        .map(|index| InvocationRecord {
            decline: None,
            cancellation_delivery: None,
            resumed_from: None,
            target_event_offset: None,
            submission: SubmissionMode::Immediate,
            request: ExecutionRequest {
                execution_id: ExecutionId::new(format!("input-{index}")).unwrap(),
                user_message: UserMessage::text_only(
                    PromptText::new("x".repeat(ExecutionRequest::MAX_MESSAGE_BYTES)).unwrap(),
                ),
                estimated_input_tokens: 1,
                reserved_output_tokens: 1,
            },
            actor: ActionContext::new("user", "fixture", "send").unwrap(),
            initiation: Initiation::owner(),
            host_facts: None,
            notes: Vec::new(),
            handoff: None,
            acknowledgement: SubmissionAcknowledgement::Pending,
            events: Vec::new(),
            scheduling: Vec::new(),
            cancellation: None,
            provider_report: None,
            local_cancellation: None,
            local_outcome: None,
            result: None,
        })
        .collect();
    SessionSnapshot {
        model_change: None,
        current_configuration: None,
        id: SessionId::new("conversation").unwrap(),
        provider: ProviderIdentity::new("provider", "model", "workspace").unwrap(),
        provider_context: ProviderContext::Absent,
        invocations,
        queue_history: Vec::new(),
        lease: None,
        artifacts: Vec::new(),
        handoffs: Vec::new(),
        notes: Vec::new(),
        plan: None,
        earlier_plans: Vec::new(),
        turn_outcomes: Vec::new(),
        unreleased: Vec::new(),
        comments_owed: Vec::new(),
        receipts: Vec::new(),
    }
}

#[cfg(test)]
#[path = "../../../../tests/infrastructure/session_storage/decline_receipts.rs"]
mod decline_receipts;
