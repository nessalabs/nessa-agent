//! Version 1 semantic fact bodies using the existing typed snapshot field mappings.
//! The physical frame and the application fold are separate boundaries.

use nessa_agent_domain::model_metadata::value_objects::EffortLevel;

use super::{
    cancellation::Cancellation,
    errors::{Outcome, SavedError},
    handoffs::WireHandoff,
    leases::WireLease,
    notes::{WireNote, WireNoteRetired},
    permissions::Actor,
    queue_order::QueueEvent,
    records::{Acknowledgement, CancellationContext, Event, Metadata, Provider},
    scheduling::SchedulingEvent,
    settlement::Settlement,
    steps::{to_current, RecordStep, Unread, RECORD_STEPS},
    tools::corrupt,
};
#[cfg(test)]
use nessa_agent_domain::agent_execution::sessions::ExecutionSessionId;
use nessa_agent_domain::agent_execution::{executions::ExecutionId, sessions::SessionId};
use nessa_agent_ports::agent_execution::{
    providers::{
        ApprovalMode, ExecutionReport, ModelChange, ModelChangeRecord, ModelChangeTiming,
        ModelConfiguration, SessionConfigurationKind, SessionConfigurationRecord,
    },
    sessions::{ProviderContext, SessionChange, SessionSaveUnit, StorageError},
};
use serde::de::{DeserializeSeed, Deserializer, Error, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Number, Value};
use std::fmt;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SavedConfigurationChange {
    before: Option<SavedModelConfiguration>,
    after: SavedModelConfiguration,
    actor: Actor,
    kind: String,
}
impl From<&SessionConfigurationRecord> for SavedConfigurationChange {
    fn from(record: &SessionConfigurationRecord) -> Self {
        Self {
            before: record.before().map(Into::into),
            after: record.after().into(),
            actor: record.actor().into(),
            kind: match record.kind() {
                SessionConfigurationKind::Model => "model",
                SessionConfigurationKind::ApprovalMode => "approvalMode",
                SessionConfigurationKind::EffortLevel => "effortLevel",
            }
            .into(),
        }
    }
}
impl SavedConfigurationChange {
    pub(super) fn decode(self) -> Result<SessionConfigurationRecord, StorageError> {
        let kind = match self.kind.as_str() {
            "model" => SessionConfigurationKind::Model,
            "approvalMode" => SessionConfigurationKind::ApprovalMode,
            "effortLevel" => SessionConfigurationKind::EffortLevel,
            _ => return Err(corrupt("unknown configuration change kind")),
        };
        Ok(SessionConfigurationRecord::new(
            self.before
                .map(SavedModelConfiguration::decode)
                .transpose()?,
            self.after.decode()?,
            self.actor.decode()?,
            kind,
        ))
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SavedModelChange {
    before: Provider,
    after: Provider,
    context: String,
    actor: Actor,
    before_configuration: SavedModelConfiguration,
    requested_configuration: SavedModelConfiguration,
    configuration: SavedModelConfiguration,
    timing: Option<String>,
}
impl From<&ModelChangeRecord> for SavedModelChange {
    fn from(record: &ModelChangeRecord) -> Self {
        let change = record.change();
        Self {
            before: Provider {
                name: change.before().name().into(),
                model_id: change.before().model_id().into(),
                context: change.before().context().into(),
            },
            after: Provider {
                name: change.after().name().into(),
                model_id: change.after().model_id().into(),
                context: change.after().context().into(),
            },
            context: change.context().into(),
            actor: record.actor().into(),
            before_configuration: change.prior_configuration().into(),
            requested_configuration: change.requested_configuration().into(),
            configuration: record.configuration().into(),
            timing: record.timing().map(|timing| {
                match timing {
                    ModelChangeTiming::SubsequentResponses => "subsequentResponses",
                    ModelChangeTiming::NextTurn => "nextTurn",
                }
                .into()
            }),
        }
    }
}
impl SavedModelChange {
    pub(super) fn decode(self) -> Result<ModelChangeRecord, StorageError> {
        Ok(ModelChangeRecord::new(
            ModelChange::restore(
                self.before.decode()?,
                self.after.decode()?,
                self.context,
                self.before_configuration.decode()?,
                self.requested_configuration.decode()?,
            )
            .map_err(corrupt)?,
            self.actor.decode()?,
            self.configuration.decode()?,
            self.timing
                .map(|timing| match timing.as_str() {
                    "subsequentResponses" => Ok(ModelChangeTiming::SubsequentResponses),
                    "nextTurn" => Ok(ModelChangeTiming::NextTurn),
                    _ => Err(corrupt("unknown model application boundary")),
                })
                .transpose()?,
        ))
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SavedModelConfiguration {
    approval_mode: Option<String>,
    effort_level: Option<String>,
}
impl From<&ModelConfiguration> for SavedModelConfiguration {
    fn from(value: &ModelConfiguration) -> Self {
        Self {
            approval_mode: value.approval_mode().map(|mode| mode.as_str().into()),
            effort_level: value.effort_level().map(|level| level.as_str().into()),
        }
    }
}
impl SavedModelConfiguration {
    pub(super) fn decode(self) -> Result<ModelConfiguration, StorageError> {
        let mode = self
            .approval_mode
            .map(|mode| match mode.as_str() {
                "ask" => Ok(ApprovalMode::Ask),
                "auto" => Ok(ApprovalMode::Auto),
                "full" => Ok(ApprovalMode::Full),
                _ => Err(corrupt("unknown model approval preset")),
            })
            .transpose()?;
        let effort = self
            .effort_level
            .map(EffortLevel::new)
            .transpose()
            .map_err(corrupt)?;
        Ok(ModelConfiguration::new(mode, effort))
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum WireChange<E = Event> {
    ModelChanged(SavedModelChange),
    ConfigurationChanged(SavedConfigurationChange),
    Opened {
        id: String,
        provider: Provider,
        context: Option<super::context::Context>,
    },
    InputAccepted {
        metadata: Box<Metadata>,
        scheduling: Vec<SchedulingEvent>,
    },
    QueueDecision(QueueEvent),
    SchedulingTransition {
        execution_id: String,
        event: SchedulingEvent,
    },
    DeclinePrepared {
        execution_id: String,
        decision: super::records::SavedDecline,
    },
    DeclineAcknowledged {
        execution_id: String,
    },
    CancellationPrepared {
        execution_id: String,
        decision: super::records::SavedCancellation,
    },
    CancellationAcknowledged {
        execution_id: String,
    },
    HandoffTaken {
        execution_id: String,
        handoff: String,
    },
    ProviderObservation(E),
    ReceiptUpdated {
        execution_id: String,
        before: Acknowledgement,
        after: Acknowledgement,
    },
    StopAsked {
        execution_id: String,
        event: Cancellation,
    },
    ProviderReport {
        execution_id: String,
        report: Box<Settlement>,
        local_stop: Option<Cancellation>,
    },
    LocalSettlement {
        execution_id: String,
        before: Option<Result<Outcome, SavedError>>,
        after: Result<Outcome, SavedError>,
        local_outcome: Option<Outcome>,
    },
    ProviderContext {
        before: Option<super::context::Context>,
        after: Option<super::context::Context>,
    },
    ProviderIdentityChanged {
        before: Provider,
        after: Provider,
    },
    Lease(WireLease),
    Note(WireNote),
    NoteRetired(WireNoteRetired),
    Handoff(WireHandoff),
    Plan(super::plans::WirePlan),
    View(super::views::WireView),
    TurnOutcome(super::turn_outcomes::WireTurnOutcome),
    PostsOnly,
    Post(super::posts::WirePost),
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireBatch<C = WireChange> {
    /// Required. A batch with no `schemaVersion` is refused in preflight as
    /// another version.
    #[serde(rename = "schemaVersion")]
    schema_version: u64,
    changes: Vec<C>,
}

fn encode_result(
    value: &Result<
        nessa_agent_domain::agent_execution::executions::ExecutionOutcome,
        nessa_agent_ports::agent_execution::agents::AgentError,
    >,
) -> Result<Outcome, SavedError> {
    value.clone().map(Into::into).map_err(Into::into)
}

impl<'a> From<&'a SessionChange> for WireChange<Event<&'a str>> {
    fn from(value: &'a SessionChange) -> Self {
        match value {
            SessionChange::ModelChanged(record) => Self::ModelChanged(record.into()),
            SessionChange::ConfigurationChanged(record) => {
                Self::ConfigurationChanged(record.into())
            }
            SessionChange::Opened {
                id,
                provider,
                context,
            } => Self::Opened {
                id: id.as_str().into(),
                provider: Provider {
                    name: provider.name().into(),
                    model_id: provider.model_id().into(),
                    context: provider.context().into(),
                },
                context: super::context::encode(context),
            },
            SessionChange::InputAccepted(record) => Self::InputAccepted {
                metadata: Box::new(Metadata::from(record.as_ref())),
                scheduling: record
                    .scheduling
                    .iter()
                    .cloned()
                    .map(SchedulingEvent::from)
                    .collect(),
            },
            SessionChange::QueueDecision(decision) => Self::QueueDecision(decision.into()),
            SessionChange::SchedulingTransition {
                execution_id,
                event,
            } => Self::SchedulingTransition {
                execution_id: execution_id.as_str().into(),
                event: event.clone().into(),
            },
            SessionChange::DeclinePrepared {
                execution_id,
                decision,
            } => Self::DeclinePrepared {
                execution_id: execution_id.as_str().into(),
                decision: decision.into(),
            },
            SessionChange::DeclineAcknowledged { execution_id } => Self::DeclineAcknowledged {
                execution_id: execution_id.as_str().into(),
            },
            SessionChange::CancellationPrepared {
                execution_id,
                decision,
            } => Self::CancellationPrepared {
                execution_id: execution_id.as_str().into(),
                decision: decision.into(),
            },
            SessionChange::HandoffTaken {
                execution_id,
                handoff,
            } => Self::HandoffTaken {
                execution_id: execution_id.as_str().to_owned(),
                handoff: handoff.as_str().to_owned(),
            },
            SessionChange::CancellationAcknowledged { execution_id } => {
                Self::CancellationAcknowledged {
                    execution_id: execution_id.as_str().into(),
                }
            }
            SessionChange::ProviderObservation(event) => Self::ProviderObservation(event.into()),
            SessionChange::ReceiptUpdated {
                execution_id,
                before,
                after,
            } => Self::ReceiptUpdated {
                execution_id: execution_id.as_str().into(),
                before: before.into(),
                after: after.into(),
            },
            SessionChange::StopAsked {
                execution_id,
                event,
            } => Self::StopAsked {
                execution_id: execution_id.as_str().into(),
                event: event.into(),
            },
            SessionChange::ProviderReport {
                execution_id,
                report,
                local_stop,
            } => Self::ProviderReport {
                execution_id: execution_id.as_str().into(),
                report: Box::new(report.clone().into()),
                local_stop: local_stop.as_ref().map(Into::into),
            },
            SessionChange::LocalSettlement {
                execution_id,
                before,
                after,
                local_outcome,
            } => Self::LocalSettlement {
                execution_id: execution_id.as_str().into(),
                before: before.as_ref().map(encode_result),
                after: encode_result(after),
                local_outcome: local_outcome.map(Into::into),
            },
            SessionChange::ProviderContext { before, after } => Self::ProviderContext {
                before: super::context::encode(before),
                after: super::context::encode(after),
            },
            SessionChange::ProviderIdentityChanged { before, after } => {
                Self::ProviderIdentityChanged {
                    before: before.into(),
                    after: after.into(),
                }
            }
            SessionChange::Lease(record) => Self::Lease(record.into()),
            SessionChange::Note(record) => Self::Note(record.into()),
            SessionChange::NoteRetired(record) => Self::NoteRetired(record.into()),
            SessionChange::Handoff(record) => Self::Handoff(record.into()),
            SessionChange::Plan(record) => Self::Plan(record.into()),
            SessionChange::View(record) => Self::View(record.into()),
            SessionChange::TurnOutcome(record) => Self::TurnOutcome(record.into()),
            SessionChange::PostsOnly => Self::PostsOnly,
            SessionChange::Post(record) => Self::Post(record.into()),
        }
    }
}

impl TryFrom<WireChange> for SessionChange {
    type Error = StorageError;

    fn try_from(value: WireChange) -> Result<Self, Self::Error> {
        Ok(match value {
            WireChange::ModelChanged(record) => Self::ModelChanged(record.decode()?),
            WireChange::ConfigurationChanged(record) => {
                Self::ConfigurationChanged(record.decode()?)
            }
            WireChange::Opened {
                id,
                provider,
                context,
            } => Self::Opened {
                id: SessionId::new(id).map_err(corrupt)?,
                provider: provider.decode()?,
                context: super::context::decode(context)?,
            },
            WireChange::InputAccepted {
                metadata,
                scheduling,
            } => {
                let mut record = metadata.decode()?;
                record.scheduling = scheduling
                    .into_iter()
                    .map(SchedulingEvent::decode)
                    .collect::<Result<_, _>>()?;
                Self::InputAccepted(Box::new(record))
            }
            WireChange::QueueDecision(decision) => Self::QueueDecision(decision.decode()?),
            WireChange::SchedulingTransition {
                execution_id,
                event,
            } => Self::SchedulingTransition {
                execution_id: ExecutionId::new(execution_id).map_err(corrupt)?,
                event: event.decode()?,
            },
            WireChange::DeclinePrepared {
                execution_id,
                decision,
            } => Self::DeclinePrepared {
                execution_id: ExecutionId::new(execution_id).map_err(corrupt)?,
                decision: decision.decode()?,
            },
            WireChange::DeclineAcknowledged { execution_id } => Self::DeclineAcknowledged {
                execution_id: ExecutionId::new(execution_id).map_err(corrupt)?,
            },
            WireChange::CancellationPrepared {
                execution_id,
                decision,
            } => Self::CancellationPrepared {
                execution_id: ExecutionId::new(execution_id).map_err(corrupt)?,
                decision: decision.decode()?,
            },
            WireChange::HandoffTaken {
                execution_id,
                handoff,
            } => Self::HandoffTaken {
                execution_id: ExecutionId::new(execution_id).map_err(corrupt)?,
                handoff: nessa_agent_ports::agent_execution::sessions::HandoffId::new(handoff)
                    .map_err(corrupt)?,
            },
            WireChange::CancellationAcknowledged { execution_id } => {
                Self::CancellationAcknowledged {
                    execution_id: ExecutionId::new(execution_id).map_err(corrupt)?,
                }
            }
            WireChange::ProviderObservation(_) => {
                return Err(corrupt("provider observation requires folded context"));
            }
            WireChange::ReceiptUpdated {
                execution_id,
                before,
                after,
            } => Self::ReceiptUpdated {
                execution_id: ExecutionId::new(execution_id).map_err(corrupt)?,
                before: before.try_into()?,
                after: after.try_into()?,
            },
            WireChange::StopAsked {
                execution_id,
                event,
            } => Self::StopAsked {
                execution_id: ExecutionId::new(execution_id).map_err(corrupt)?,
                event: event.decode()?,
            },
            WireChange::ProviderReport {
                execution_id,
                report,
                local_stop,
            } => Self::ProviderReport {
                execution_id: ExecutionId::new(execution_id).map_err(corrupt)?,
                report: ExecutionReport::try_from(*report)?,
                local_stop: local_stop.map(Cancellation::decode).transpose()?,
            },
            WireChange::LocalSettlement {
                execution_id,
                before,
                after,
                local_outcome,
            } => Self::LocalSettlement {
                execution_id: ExecutionId::new(execution_id).map_err(corrupt)?,
                before: before.map(super::errors::decode_result).transpose()?,
                after: super::errors::decode_result(after)?,
                local_outcome: local_outcome.map(Into::into),
            },
            WireChange::ProviderContext { before, after } => Self::ProviderContext {
                before: super::context::decode(before)?,
                after: super::context::decode(after)?,
            },
            WireChange::ProviderIdentityChanged { before, after } => {
                Self::ProviderIdentityChanged {
                    before: before.decode()?,
                    after: after.decode()?,
                }
            }
            WireChange::Lease(record) => Self::Lease(record.decode()?),
            WireChange::Note(record) => Self::Note(record.decode()?),
            WireChange::NoteRetired(record) => Self::NoteRetired(record.decode()?),
            WireChange::Handoff(record) => Self::Handoff(record.decode()?),
            WireChange::Plan(record) => Self::Plan(record.decode()?),
            WireChange::View(record) => Self::View(record.decode()?),
            WireChange::TurnOutcome(record) => Self::TurnOutcome(record.decode()?),
            WireChange::PostsOnly => Self::PostsOnly,
            WireChange::Post(record) => Self::Post(record.decode()?),
        })
    }
}

fn decode_wire_change(
    wire: WireChange,
    context: &mut ProviderContext,
) -> Result<SessionChange, StorageError> {
    match wire {
        WireChange::ProviderObservation(event) => {
            let provider_context = context
                .recorded()
                .ok_or_else(|| corrupt("provider observation has no provider context"))?;
            let execution_id = ExecutionId::new(&event.execution_id).map_err(corrupt)?;
            Ok(SessionChange::ProviderObservation(event.decode(
                CancellationContext::AtFact(provider_context),
                &execution_id,
            )?))
        }
        other => {
            let change: SessionChange = other.try_into()?;
            match &change {
                SessionChange::Opened { context: next, .. }
                | SessionChange::ProviderContext { after: next, .. } => {
                    *context = next.clone();
                }
                _ => {}
            }
            Ok(change)
        }
    }
}

pub fn encode_batch(changes: &[SessionChange]) -> Result<Vec<u8>, StorageError> {
    SessionSaveUnit::check_changes(changes)?;
    let bytes = serde_json::to_vec(&WireBatch {
        schema_version: StorageError::SCHEMA_VERSION,
        changes: changes.iter().map(WireChange::from).collect(),
    })
    .map_err(corrupt)?;
    crate::save_group::validate_unit_payload(&bytes)?;
    super::decode::preflight_semantic_batch(bytes.as_slice())?;
    Ok(bytes)
}

pub fn decode_batch(
    bytes: &[u8],
    context: &ProviderContext,
) -> Result<Vec<SessionChange>, StorageError> {
    decode_batch_with(bytes, context, RECORD_STEPS)
}

pub(super) fn decode_batch_with(
    bytes: &[u8],
    context: &ProviderContext,
    steps: &[RecordStep],
) -> Result<Vec<SessionChange>, StorageError> {
    let bytes = to_current(bytes, steps).map_err(|unread| unread.error)?;
    let batch: WireBatch = serde_json::from_slice(&bytes).map_err(corrupt)?;
    let _ = batch.schema_version;
    let mut context = context.clone();
    let changes = batch
        .changes
        .into_iter()
        .map(|wire| decode_wire_change(wire, &mut context))
        .collect::<Result<Vec<_>, _>>()?;
    SessionSaveUnit::check_changes(&changes)?;
    Ok(changes)
}

/// One change inside a batch the preflight accepted.
pub(crate) enum ReadChange {
    /// The change decoded.
    Decoded(Box<SessionChange>),
    /// The change did not decode. `lease` is set when the object is a lease.
    Failed { lease: bool },
}

/// A save unit read one change at a time. [`BatchRead::Whole`] means the unit
/// itself cannot be read, so none of its changes apply.
pub(crate) enum BatchRead {
    /// Preflight failed, or the body is not a batch of changes. `lease` is
    /// set when that failure is a lease object of a current record.
    Whole { lease: bool },
    /// Preflight passed. A failed change hides the rest of the unit.
    Changes(Vec<ReadChange>),
}

/// Read a save unit without refusing the chat. A version or shape this build
/// does not read is [`BatchRead::Whole`]. A single change that does not decode
/// is [`ReadChange::Failed`] and the changes after it are not returned.
pub(crate) fn read_batch(bytes: &[u8], context: &ProviderContext) -> BatchRead {
    read_batch_with(bytes, context, RECORD_STEPS)
}

pub(super) fn read_batch_with(
    bytes: &[u8],
    context: &ProviderContext,
    steps: &[RecordStep],
) -> BatchRead {
    let bytes = match to_current(bytes, steps) {
        Ok(bytes) => bytes,
        Err(Unread { lease, .. }) => return BatchRead::Whole { lease },
    };
    let value = match json_without_duplicate_keys(&bytes, usize::MAX) {
        Ok(value) => value,
        Err(lease) => return BatchRead::Whole { lease },
    };
    let Some(changes) = value.get("changes").and_then(|changes| changes.as_array()) else {
        return BatchRead::Whole { lease: false };
    };
    if changes.is_empty() {
        return BatchRead::Whole { lease: false };
    }
    let mut context = context.clone();
    let mut read = Vec::with_capacity(changes.len());
    for change in changes {
        let lease_object = change
            .as_object()
            .is_some_and(|object| object.contains_key("Lease"));
        let Ok(wire) = serde_json::from_value::<WireChange>(change.clone()) else {
            read.push(ReadChange::Failed {
                lease: lease_object,
            });
            break;
        };
        let lease = lease_object || matches!(wire, WireChange::Lease(_));
        match decode_wire_change(wire, &mut context) {
            Ok(decoded) => read.push(ReadChange::Decoded(Box::new(decoded))),
            Err(_) => {
                read.push(ReadChange::Failed { lease });
                break;
            }
        }
    }
    BatchRead::Changes(read)
}

/// JSON objects keep every key. A repeated name, including one written with a
/// different escape, is refused before a typed conversion can collapse it.
pub(super) fn json_without_duplicate_keys(bytes: &[u8], budget: usize) -> Result<Value, bool> {
    let lease = std::cell::Cell::new(false);
    let budget = std::cell::Cell::new(budget);
    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    let value = UniqueJson {
        in_lease: false,
        lease: &lease,
        budget: &budget,
    }
    .deserialize(&mut deserializer);
    match value {
        Ok(value) => deserializer.end().map(|()| value).map_err(|_| lease.get()),
        Err(_) => Err(lease.get()),
    }
}

struct UniqueJson<'a> {
    in_lease: bool,
    lease: &'a std::cell::Cell<bool>,
    budget: &'a std::cell::Cell<usize>,
}

impl<'de> DeserializeSeed<'de> for UniqueJson<'_> {
    type Value = Value;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> {
        deserializer.deserialize_any(UniqueJsonVisitor {
            in_lease: self.in_lease,
            lease: self.lease,
            budget: self.budget,
        })
    }
}

struct UniqueJsonVisitor<'a> {
    in_lease: bool,
    lease: &'a std::cell::Cell<bool>,
    budget: &'a std::cell::Cell<usize>,
}

impl UniqueJsonVisitor<'_> {
    fn charge<E: Error>(&self, bytes: usize) -> Result<(), E> {
        let left = (self.budget.get())
            .checked_sub(bytes.saturating_add(8))
            .ok_or_else(|| E::custom("journal value exceeds decoding budget"))?;
        self.budget.set(left);
        Ok(())
    }
}

impl<'de> Visitor<'de> for UniqueJsonVisitor<'_> {
    type Value = Value;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("JSON with unique object keys")
    }

    fn visit_bool<E: Error>(self, value: bool) -> Result<Value, E> {
        self.charge(0)?;
        Ok(Value::Bool(value))
    }

    fn visit_i64<E: Error>(self, value: i64) -> Result<Value, E> {
        self.charge(0)?;
        Ok(Value::Number(value.into()))
    }

    fn visit_u64<E: Error>(self, value: u64) -> Result<Value, E> {
        self.charge(0)?;
        Ok(Value::Number(value.into()))
    }

    fn visit_f64<E: Error>(self, value: f64) -> Result<Value, E> {
        self.charge(0)?;
        Number::from_f64(value)
            .map(Value::Number)
            .ok_or_else(|| E::custom("invalid JSON number"))
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Value, E> {
        self.charge(value.len())?;
        Ok(Value::String(value.into()))
    }

    fn visit_unit<E: Error>(self) -> Result<Value, E> {
        self.charge(0)?;
        Ok(Value::Null)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut sequence: A) -> Result<Value, A::Error> {
        self.charge(0)?;
        let mut values = Vec::new();
        while let Some(value) = sequence.next_element_seed(UniqueJson {
            in_lease: self.in_lease,
            lease: self.lease,
            budget: self.budget,
        })? {
            values.push(value);
        }
        Ok(Value::Array(values))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
        self.charge(0)?;
        let mut values = Map::new();
        while let Some(key) = map.next_key::<String>()? {
            self.charge(key.len())?;
            if values.contains_key(&key) {
                if self.in_lease || key == "Lease" {
                    self.lease.set(true);
                }
                return Err(A::Error::custom("duplicate JSON object key"));
            }
            let in_lease = self.in_lease || key == "Lease";
            values.insert(
                key,
                map.next_value_seed(UniqueJson {
                    in_lease,
                    lease: self.lease,
                    budget: self.budget,
                })?,
            );
        }
        Ok(Value::Object(values))
    }
}

#[cfg(test)]
#[path = "../../tests/session_records/snapshot/semantic.rs"]
mod tests;
