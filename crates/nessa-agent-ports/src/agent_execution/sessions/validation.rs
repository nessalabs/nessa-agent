//! Validate snapshot relationships at every storage port, including custom adapters.
mod observations;
use super::app_sources;
use super::retention::{Witness, WitnessUndo};
use super::steering_position::SteeringPosition;
use super::{
    InvocationCancellationEvent, InvocationRecord, InvocationSchedulingEvent, ProviderContext,
    SessionSnapshot, SteeringFailure, StorageError, SubmissionAcknowledgement,
};
use crate::agent_execution::agents::{validate_saved_resumption, AgentError};
use crate::agent_execution::executions::{
    limits::{validate_observation_id, ObservationUsage, MAX_RETAINED_OUTPUT_EVENTS},
    ExecutionEvent, ExecutionUpdate, SubmissionMode,
};
use crate::agent_execution::providers::{ExecutionReport, ExecutionReportSource};
use nessa_agent_domain::agent_execution::{
    executions::{
        ExecutionOutcome, InvocationHistory, InvocationObservation, InvocationStage, QueueMutation,
        SchedulingCause,
    },
    permissions::{PermissionCancellationReasonView, PermissionStateView, RefusalOutcome},
    tools::{McpTool, ToolCallId},
};
use observations::{ObservationUndo, Observations};
use std::{collections::HashMap, fmt::Display};

#[cfg(any(test, feature = "test-support"))]
use std::cell::Cell;

#[cfg(any(test, feature = "test-support"))]
std::thread_local! {
    #[doc(hidden)]
    pub static VALIDATION_CALLS: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
}

/// The retained terminal prefix a fresh context may exclude from its admission.
/// A known result preceding its final scheduling write is still pending here.
pub fn terminal_prefix(invocations: &[InvocationRecord]) -> usize {
    invocations
        .iter()
        .take_while(|record| {
            record.scheduling.last().map_or_else(
                || record.result.is_some(),
                |event| {
                    matches!(
                        event.stage,
                        InvocationStage::Settled | InvocationStage::Cancelled
                    )
                },
            )
        })
        .count()
}

fn corrupt(error: impl Display) -> StorageError {
    StorageError::Corrupt(error.to_string())
}

pub(super) struct InvocationContinuation {
    pub(super) history: Option<InvocationHistory>,
    usage: ObservationUsage,
    observations: Observations,
    witness: Option<Witness>,
}
pub(super) struct InvocationObservationUndo {
    usage: ObservationUsage,
    observation: ObservationUndo,
    witness: WitnessUndo,
    created_witness: bool,
}
impl InvocationContinuation {
    /// Rebuild from a whole snapshot. The snapshot holds only its final
    /// provider context, so a cancellation recorded under an earlier one is
    /// accepted here; the fact that recorded it checked it against the
    /// context then in force.
    pub(super) fn rebuild(
        snapshot: &SessionSnapshot,
        invocation: &InvocationRecord,
    ) -> Result<Self, StorageError> {
        let mut state = Self::empty(invocation)?;
        for (index, event) in invocation.events.iter().enumerate() {
            state.observe(&snapshot.provider_context, invocation, index, event)?;
        }
        Ok(state)
    }
    pub(super) fn empty(invocation: &InvocationRecord) -> Result<Self, StorageError> {
        super::authorship::validate_message_author(
            &invocation.initiation,
            &invocation.request.user_message,
        )
        .map_err(corrupt)?;
        invocation
            .request
            .validate_message_size()
            .map_err(corrupt)?;
        if invocation.events.capacity() > MAX_RETAINED_OUTPUT_EVENTS {
            return Err(corrupt(
                "retained observation capacity exceeds per-invocation limit",
            ));
        }
        if let Some(first) = invocation.scheduling.first() {
            validate_admission_actor(invocation, first)?;
        }
        Ok(Self {
            history: Some(invocation_history(invocation)?),
            usage: ObservationUsage::default(),
            observations: Observations::default(),
            witness: None,
        })
    }
    pub(super) fn observe(
        &mut self,
        context: &ProviderContext,
        record: &InvocationRecord,
        index: usize,
        event: &ExecutionEvent,
    ) -> Result<InvocationObservationUndo, StorageError> {
        event.validate_payload_size().map_err(corrupt)?;
        let usage = self.usage.with_event(event).map_err(corrupt)?;
        let observation = self.observations.observe(record, index, event)?;
        let created_witness = self.witness.is_none();
        if created_witness {
            let witness = context
                .recorded()
                .ok_or_else(|| corrupt("provider observations require context"))
                .and_then(|context| {
                    Witness::new(context.clone(), record.request.execution_id.clone())
                        .map_err(corrupt)
                });
            match witness {
                Ok(witness) => self.witness = Some(witness),
                Err(error) => {
                    self.observations.restore(observation);
                    return Err(error);
                }
            }
        }
        let witness = match self
            .witness
            .as_mut()
            .expect("initialized witness")
            .observe(event)
        {
            Ok(undo) => undo,
            Err(error) => {
                self.observations.restore(observation);
                if created_witness {
                    self.witness = None;
                }
                return Err(corrupt(error));
            }
        };
        let old_usage = std::mem::replace(&mut self.usage, usage);
        Ok(InvocationObservationUndo {
            usage: old_usage,
            observation,
            witness,
            created_witness,
        })
    }
    pub(super) fn restore_observation(&mut self, undo: InvocationObservationUndo) {
        self.witness
            .as_mut()
            .expect("retained witness")
            .restore(undo.witness);
        if undo.created_witness {
            self.witness = None;
        }
        self.observations.restore(undo.observation);
        self.usage = undo.usage;
    }
    /// The MCP tool `tool_id` was observed calling in `record`, the
    /// invocation this continuation is of, with the index of the event that
    /// first observed it so.
    pub(super) fn mcp_tool<'a>(
        &self,
        record: &'a InvocationRecord,
        tool_id: &ToolCallId,
    ) -> Option<(usize, &'a McpTool)> {
        self.observations.mcp_tool_call(tool_id).and_then(|index| {
            app_sources::mcp_tool_call(record.events[index].update()).map(|(_, tool)| (index, tool))
        })
    }
    pub(super) fn retained_bytes(&self) -> usize {
        self.observations
            .retained_bytes()
            .saturating_add(self.witness.as_ref().map_or(0, Witness::retained_bytes))
    }
}

#[doc(hidden)]
pub fn validate(snapshot: &SessionSnapshot) -> Result<(), StorageError> {
    continuation(snapshot).map(drop)
}

pub(super) fn continuation(
    snapshot: &SessionSnapshot,
) -> Result<Vec<InvocationContinuation>, StorageError> {
    // The last model change chose the provider and the model. The context
    // part of the fingerprint may have changed since
    // (`ProviderIdentityChanged`, which keeps the name and the model): the
    // saved context was not restored here, or it was and a new native
    // session was opened in its place.
    if snapshot.model_change.as_ref().is_some_and(|record| {
        let chosen = record.change().after();
        chosen.name() != snapshot.provider.name()
            || chosen.model_id() != snapshot.provider.model_id()
    }) {
        return Err(StorageError::IdentityMismatch);
    }

    match snapshot.current_configuration.as_ref() {
        Some(record) => record
            .validate_relationship(snapshot.model_change.as_ref())
            .map_err(corrupt)?,
        None if snapshot.model_change.is_some() => {
            return Err(corrupt("model change lacks current configuration"))
        }
        None => {}
    }
    #[cfg(any(test, feature = "test-support"))]
    VALIDATION_CALLS.with(|calls| {
        let (full, history) = calls.get();
        calls.set((full + 1, history));
    });
    snapshot
        .provider_context
        .validate_admission(
            snapshot.invocations.len(),
            terminal_prefix(&snapshot.invocations),
        )
        .map_err(corrupt)?;
    super::notes::validate_saved(snapshot)?;
    super::handoffs::validate_saved(snapshot)?;
    super::plans::validate_saved(snapshot)?;
    super::turn_outcomes::validate_saved(snapshot)?;
    super::posts::validate_saved(snapshot)?;
    let _ = super::queue_validation::replay(snapshot)?;
    snapshot
        .provider_context
        .validate_evidence(
            snapshot
                .invocations
                .iter()
                .any(|invocation| !invocation.events.is_empty()),
            snapshot
                .invocations
                .iter()
                .any(|invocation| invocation.provider_report.is_some()),
            snapshot.invocations.iter().any(|invocation| {
                invocation.scheduling.iter().any(|event| {
                    matches!(
                        event.stage,
                        InvocationStage::Running | InvocationStage::Injected
                    )
                })
            }),
            SteeringPosition::any_saved(&snapshot.invocations)?,
            snapshot
                .queue_history
                .iter()
                .any(|record| matches!(&record.mutation, QueueMutation::Selected { .. })),
        )
        .map_err(corrupt)?;
    let mut states = Vec::with_capacity(snapshot.invocations.len());
    let mut identities = HashMap::with_capacity(snapshot.invocations.len());
    let mut event_counts = HashMap::new();
    // The invocations already walked, by identity: a message is asked
    // against those before it, through each one's observation index.
    let mut positions = HashMap::with_capacity(snapshot.invocations.len());
    for invocation in &snapshot.invocations {
        validate_saved_resumption(
            invocation,
            invocation.resumed_from.as_ref().and_then(|source| {
                positions
                    .get(source)
                    .map(|&index: &usize| &snapshot.invocations[index])
            }),
        )?;
        // The snapshot holds a steered message's target whole, so the offset
        // bounds which of its calls came before the message.
        let steered = SteeringPosition::saved(invocation)?;
        app_sources::validate_saved(
            &invocation.request.user_message,
            steered,
            |execution, tool| {
                positions.get(execution).and_then(|&index: &usize| {
                    InvocationContinuation::mcp_tool(
                        &states[index],
                        &snapshot.invocations[index],
                        tool,
                    )
                })
            },
        )
        .map_err(corrupt)?;
        if let Some(position) = steered {
            // A target with no preceding history at all fails the same way an
            // offset past that history does: neither can be a position in it.
            if event_counts
                .get(position.target())
                .is_none_or(|count| position.offset() > *count)
            {
                return Err(corrupt(
                    "steering offset is outside the preceding target history",
                ));
            }
        }
        event_counts.insert(
            invocation.request.execution_id.clone(),
            invocation.events.len(),
        );
        let state = InvocationContinuation::rebuild(snapshot, invocation)?;
        let history = state.history.as_ref().expect("rebuilt history");
        // Derive target eligibility once per record, without rescanning a long
        // prior execution for every subsequent steering input.
        if identities
            .insert(
                &invocation.request.execution_id,
                history.validate_steering_target().is_ok(),
            )
            .is_some()
        {
            return Err(corrupt("execution identity occurs in multiple invocations"));
        }
        if let Some(first) = invocation.scheduling.first() {
            validate_admission_actor(invocation, first)?;
        }
        if let Some(target) = steered.map(SteeringPosition::target) {
            if target == &invocation.request.execution_id || !identities.contains_key(target) {
                return Err(corrupt("steering target is not a prior invocation"));
            }
            if identities.get(target) != Some(&true) {
                return Err(corrupt("steering target was never dispatched"));
            }
        }
        positions.insert(&invocation.request.execution_id, states.len());
        states.push(state);
    }
    Ok(states)
}

pub(super) fn validate_admission_actor(
    record: &InvocationRecord,
    event: &InvocationSchedulingEvent,
) -> Result<(), StorageError> {
    if event.actor.as_ref() != Some(&record.actor) {
        return Err(corrupt(
            "submission actor disagrees with scheduling admission",
        ));
    }
    Ok(())
}

/// A cancellation names the provider context in force when it was recorded.
/// The fact that records it is the one place that context is known, so the
/// check is made there; a later provider-context revision does not recheck
/// it, and a whole snapshot, which holds only its final context, checks only
/// [`validate_observation_identity`].
pub(super) fn validate_observation_context(
    context: &ProviderContext,
    event: &ExecutionEvent,
) -> Result<(), StorageError> {
    validate_observation_identity(event)?;
    match event.update() {
        ExecutionUpdate::PermissionCancelled(record)
            if context.recorded() != Some(record.session_id()) =>
        {
            Err(corrupt(
                "cancellation belongs to a different session or invocation",
            ))
        }
        _ => Ok(()),
    }
}

/// The checks on a cancellation that hold whatever context is current: its
/// identities are bounded and it names its own invocation.
pub(super) fn validate_observation_identity(event: &ExecutionEvent) -> Result<(), StorageError> {
    let ExecutionUpdate::PermissionCancelled(record) = event.update() else {
        return Ok(());
    };
    validate_observation_id(record.request().id().as_str()).map_err(corrupt)?;
    validate_observation_id(record.request().tool_id().as_str()).map_err(corrupt)?;
    if record.request().execution_id() != event.execution_id() {
        return Err(corrupt(
            "cancellation belongs to a different session or invocation",
        ));
    }
    Ok(())
}

pub(super) fn validate_steering_failure(
    record: &InvocationRecord,
    edge: &InvocationSchedulingEvent,
) -> Result<(), StorageError> {
    if edge.steering_failure.is_some()
        && (record.submission != SubmissionMode::Steering
            || edge.before != Some(InvocationStage::Queued)
            || !matches!(
                edge.stage,
                InvocationStage::Settled | InvocationStage::Cancelled
            )
            || edge.cause == SchedulingCause::NotResumed
            || record.result.is_none()
            || record.acknowledgement != SubmissionAcknowledgement::Pending)
    {
        return Err(corrupt("steering failure contradicts submission evidence"));
    }
    if let Some(result) = &record.result {
        validate_steering_result(edge, result)?;
    }
    Ok(())
}

fn validate_steering_result(
    edge: &InvocationSchedulingEvent,
    result: &Result<ExecutionOutcome, AgentError>,
) -> Result<(), StorageError> {
    if edge.steering_failure.is_some() && result.is_ok()
        || (edge.steering_failure == Some(SteeringFailure::NotDelivered)
            || edge.stage == InvocationStage::Injected)
            && result
                .as_ref()
                .is_err_and(AgentError::contains_unconfirmed_steering)
    {
        return Err(corrupt("local settlement contradicts steering evidence"));
    }
    Ok(())
}

/// Rebuild history authority from a boundary projection. Live mutations and
/// restoration use this same entity; the DTO cannot authorize a transition.
pub fn invocation_history(
    invocation: &InvocationRecord,
) -> Result<InvocationHistory, StorageError> {
    if let Some(decision) = &invocation.cancellation_delivery {
        validate_cancellation_delivery(invocation, decision)?;
    }
    if let Some(decision) = &invocation.decline {
        validate_decline(invocation, decision)?;
    }
    #[cfg(any(test, feature = "test-support"))]
    VALIDATION_CALLS.with(|calls| {
        let (full, history) = calls.get();
        calls.set((full, history + 1));
    });
    if let Some(result) = &invocation.result {
        validate_local_result(invocation, result)?;
    }
    validate_submission_acknowledgement(&invocation.acknowledgement)?;
    let mut history = InvocationHistory::new(
        invocation.request.execution_id.clone(),
        invocation.submission,
    );
    if let Some(asked) = &invocation.stop_asked {
        asked.turn_stop()?;
    }
    if let Some(cancellation) = &invocation.cancellation {
        history
            .record_cancellation(cancellation.cancellation()?)
            .map_err(corrupt)?;
    }
    for event in &invocation.scheduling {
        validate_steering_failure(invocation, event)?;
        history
            .schedule(event.transition().map_err(corrupt)?)
            .map_err(corrupt)?;
    }
    if let Some(outcome) = invocation.local_outcome {
        history.record_local_outcome(outcome).map_err(corrupt)?;
    }
    if let Some(result) = &invocation.result {
        history
            .record_local_result(result.as_ref().copied().map_err(|_| ()))
            .map_err(corrupt)?;
    }
    for event in &invocation.events {
        let observation = match event.update() {
            ExecutionUpdate::Finished(outcome) => InvocationObservation::Finished(*outcome),
            ExecutionUpdate::PermissionCancelled(_) => {
                InvocationObservation::PermissionCancellation
            }
            _ => InvocationObservation::Output,
        };
        history
            .observe(event.execution_id(), observation)
            .map_err(corrupt)?;
    }
    record_report(
        &mut history,
        invocation.provider_report.as_ref(),
        invocation.local_cancellation.as_ref(),
        invocation.scheduling.last(),
    )?;
    history.validate_checkpoint().map_err(corrupt)?;
    Ok(history)
}

impl InvocationRecord {
    /// The outcome the agent itself gave, as the domain reads the saved facts.
    /// `None` too for a record whose facts contradict each other.
    #[doc(hidden)]
    pub fn agent_outcome(&self) -> Option<ExecutionOutcome> {
        let told = self.provider_report.is_some()
            || self
                .events
                .iter()
                .any(|event| matches!(event.update(), ExecutionUpdate::Finished(_)));
        told.then(|| invocation_history(self).ok()?.agent_outcome())
            .flatten()
    }

    /// Whether the ending the domain gives this turn is that it finished,
    /// even when its own result is a failure.
    #[doc(hidden)]
    pub fn settles_as_finished(&self) -> bool {
        invocation_history(self).is_ok_and(|history| {
            history.settlement_cause() == Some(SchedulingCause::ExecutionSettled)
        })
    }

    /// Whether a policy refused a tool and stopped this turn for it: the
    /// refusal saved with the turn says so, or the provider's report does.
    #[doc(hidden)]
    pub fn stopped_by_policy(&self) -> bool {
        self.provider_report
            .as_ref()
            .is_some_and(|report| report.source() == ExecutionReportSource::PolicyStop)
            || self.events.iter().any(|event| {
                let outcome = match event.update() {
                    ExecutionUpdate::ReviewDeclined(review) => Some(review.decline().outcome()),
                    ExecutionUpdate::PermissionCancelled(cancellation) => {
                        match cancellation.request().state() {
                            PermissionStateView::Cancelled { reason } => match reason.view() {
                                PermissionCancellationReasonView::Custom(custom) => {
                                    custom.hook_stop()
                                }
                                _ => None,
                            },
                            _ => None,
                        }
                    }
                    _ => None,
                };
                matches!(
                    outcome,
                    Some(RefusalOutcome::EndTurn | RefusalOutcome::CloseSession)
                )
            })
    }
}

/// A prepared decline keeps its original edge before and after application.
pub(super) fn validate_decline(
    invocation: &InvocationRecord,
    decision: &super::DeclineDecision,
) -> Result<(), StorageError> {
    let event = decision.event();
    if event.cause != SchedulingCause::NotResumed || event.actor.is_none() {
        return Err(corrupt(
            "decline preparation has no attributed NotResumed decision",
        ));
    }
    let applied = invocation.scheduling.last() == Some(event);
    if decision.acknowledged() && !applied {
        return Err(corrupt(
            "decline audit acknowledgement precedes its decision",
        ));
    }
    let prefix = if applied {
        &invocation.scheduling[..invocation.scheduling.len() - 1]
    } else {
        &invocation.scheduling[..]
    };
    let preceding = prefix
        .last()
        .ok_or_else(|| corrupt("decline has no owed stop"))?;
    if !crate::agent_execution::agents::stopped_owed(invocation, prefix.len() - 1) {
        return Err(corrupt("decline preparation does not follow owed work"));
    }
    if event.kind != preceding.kind
        || event.target != preceding.target
        || event.before != Some(preceding.stage)
    {
        return Err(corrupt("decline preparation contradicts its original stop"));
    }
    let mut history = InvocationHistory::new(
        invocation.request.execution_id.clone(),
        invocation.submission,
    );
    for edge in prefix {
        history
            .schedule(edge.transition().map_err(corrupt)?)
            .map_err(corrupt)?;
    }
    history
        .schedule(event.transition().map_err(corrupt)?)
        .map_err(corrupt)
}

/// Check one acknowledgement before it can be overwritten by another fact.
pub fn validate_submission_acknowledgement(
    acknowledgement: &SubmissionAcknowledgement,
) -> Result<(), StorageError> {
    if matches!(
        acknowledgement,
        SubmissionAcknowledgement::Failed {
            audit: None,
            storage: None
        }
    ) {
        return Err(corrupt(
            "failed submission acknowledgement has no failed boundary",
        ));
    }
    if let SubmissionAcknowledgement::Failed { audit, storage } = acknowledgement {
        if let Some(error) = audit {
            error.validate_retained_size()?;
        }
        if let Some(error) = storage {
            error.validate_retained_size()?;
        }
    }
    Ok(())
}

/// Map report origin and local stop together through the domain's history authority.
pub fn record_report(
    history: &mut InvocationHistory,
    report: Option<&ExecutionReport>,
    cancellation: Option<&InvocationCancellationEvent>,
    scheduling: Option<&InvocationSchedulingEvent>,
) -> Result<(), StorageError> {
    validate_stop_actor(cancellation, scheduling)?;
    match (report, cancellation) {
        (Some(report), Some(cancellation))
            if report.source() == ExecutionReportSource::LocalCancellation =>
        {
            history
                .record_local_cancellation(cancellation.cancellation()?)
                .map_err(corrupt)
        }
        (Some(report), None) if report.source() == ExecutionReportSource::PolicyStop => {
            history.record_provider_result(None).map_err(corrupt)
        }
        (Some(report), None) if report.source() == ExecutionReportSource::Provider => history
            .record_provider_result(
                report
                    .provider_result()
                    .map(|result| result.as_ref().copied().map_err(|_| ())),
            )
            .map_err(corrupt),
        (None, None) => Ok(()),
        _ => Err(corrupt(
            "local cancellation report and invocation stop evidence must agree",
        )),
    }
}

/// Domain transitions validate cause and initiator kind; verified actor identity
/// remains an application fact and must match both views of the same local stop.
/// A host's later decision not to resume the stopped turn
/// ([`SchedulingCause::NotResumed`]) is not that stop, and names whoever
/// decided it.
pub fn validate_stop_actor(
    cancellation: Option<&InvocationCancellationEvent>,
    scheduling: Option<&InvocationSchedulingEvent>,
) -> Result<(), StorageError> {
    if let (Some(cancellation), Some(scheduling)) = (cancellation, scheduling) {
        if scheduling.stage == InvocationStage::Cancelled
            && scheduling.cause != SchedulingCause::NotResumed
            && cancellation.actor != scheduling.actor
        {
            return Err(corrupt(
                "scheduling cancellation names a different invocation stop actor",
            ));
        }
    }
    Ok(())
}

pub(super) fn validate_local_result(
    invocation: &InvocationRecord,
    result: &Result<ExecutionOutcome, AgentError>,
) -> Result<(), StorageError> {
    if let Err(error) = result {
        error.validate_retained_size()?;
    }
    if let Some(edge) = invocation.ending() {
        validate_steering_result(edge, result)?;
    }
    if let Some(settlement) = &invocation.provider_report {
        validate_report_against_local_result(settlement, result)?;
    }
    Ok(())
}

/// A newly recorded report cannot retroactively invalidate an earlier public
/// success, even if a later diagnostic in the same batch would hide that result.
pub fn validate_report_against_local_result(
    settlement: &ExecutionReport,
    result: &Result<ExecutionOutcome, AgentError>,
) -> Result<(), StorageError> {
    if result.is_ok() {
        // The domain checks outcome agreement, including causally recorded local
        // cancellation. Public success still cannot hide report delivery or cleanup
        // failures, which the pure history deliberately does not interpret.
        if settlement.clone().into_result().is_err() {
            return Err(corrupt(
                "successful local settlement contradicts provider settlement facts",
            ));
        }
    }
    Ok(())
}

/// Apply one proposed local result against the record's prior history authority.
/// The caller mutates its projection only after this transition is accepted.
pub fn local_result_transition(
    invocation: &InvocationRecord,
    result: &Result<ExecutionOutcome, AgentError>,
) -> Result<Option<ExecutionOutcome>, StorageError> {
    validate_local_result(invocation, result)?;
    let mut history = invocation_history(invocation)?;
    history
        .record_local_result(result.as_ref().copied().map_err(|_| ()))
        .map_err(corrupt)?;
    Ok(history.local_outcome())
}

/// Validate the saved original queued cancellation against its admitted input.
pub(super) fn validate_cancellation_delivery(
    invocation: &InvocationRecord,
    decision: &super::CancellationDecision,
) -> Result<(), StorageError> {
    let event = decision.event();
    let applied = invocation.scheduling.iter().position(|edge| edge == event);
    let prefix = applied.map_or(&invocation.scheduling[..], |at| {
        &invocation.scheduling[..at]
    });
    let preceding = prefix
        .last()
        .ok_or_else(|| corrupt("cancellation preparation has no queued input"))?;
    if preceding.stage != InvocationStage::Queued
        || event.kind != preceding.kind
        || event.target != preceding.target
        || event.before != Some(InvocationStage::Queued)
        || event.stage != InvocationStage::Cancelled
    {
        return Err(corrupt(
            "cancellation preparation contradicts its queued input",
        ));
    }
    event.transition().map_err(corrupt)?;
    Ok(())
}

#[cfg(test)]
#[path = "../../../tests/application/agent_execution/sessions/context_admission.rs"]
mod context_admission_tests;
