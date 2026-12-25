//! Recovers an existing submission without repeating provider effects.
//! Saved intent verifies retries; live receipts share one settlement notification.

use super::scheduling::QueuedInvocation;
use super::{
    resumed_turn_id, AdmissionEvidence, AdmissionEvidenceFailure, AgentError, MessageRecord,
    QueueAdmission, SteeringDelivery, SteeringEvidence,
};
use crate::agent_execution::{
    executions::{ExecutionRequest, SubmissionMode, Submitter},
    sessions::{
        InvocationRecord, InvocationSchedulingEvent, SessionManager, SubmissionAcknowledgement,
    },
};
use nessa_agent_domain::agent_execution::executions::{
    ExecutionId, ExecutionOutcome, InvocationStage,
};
use std::collections::HashMap;
use tokio::sync::watch;

/// How a turn ended.
#[derive(Clone, Debug)]
pub(crate) struct Settled {
    pub(crate) result: Result<ExecutionOutcome, AgentError>,
    /// What had become of its message by then, unless the turn ended well.
    pub(crate) record: Option<MessageRecord>,
}
impl Settled {
    /// Reads the session's history once when the turn failed or was cancelled.
    pub(super) async fn of(
        manager: &SessionManager,
        id: &ExecutionId,
        result: Result<ExecutionOutcome, AgentError>,
    ) -> Self {
        let record = match &result {
            Ok(outcome) if *outcome != ExecutionOutcome::Cancelled => None,
            _ => manager.message_record(id).await,
        };
        Self { result, record }
    }
}
/// `None` until the turn has ended.
pub(crate) type Settlement = Option<Settled>;

pub(super) enum SubmissionReceipt {
    Queued {
        result: watch::Receiver<Settlement>,
        evidence: AdmissionEvidence,
    },
    Steering(Result<(ExecutionId, SteeringEvidence), AgentError>),
}

fn admission_evidence(
    acknowledgement: &SubmissionAcknowledgement,
) -> Result<AdmissionEvidence, AgentError> {
    match acknowledgement {
        SubmissionAcknowledgement::Pending => Err(AgentError::SubmissionUnresolved),
        SubmissionAcknowledgement::Acknowledged => Ok(AdmissionEvidence::Acknowledged),
        SubmissionAcknowledgement::Failed { audit, storage } => {
            AdmissionEvidenceFailure::new(audit.clone(), storage.clone())
                .map(AdmissionEvidence::Failed)
                .ok_or(AgentError::SubmissionUnresolved)
        }
    }
}

fn steering_evidence(
    acknowledgement: &SubmissionAcknowledgement,
) -> Result<SteeringEvidence, AgentError> {
    admission_evidence(acknowledgement).map(|evidence| match evidence {
        AdmissionEvidence::Acknowledged => SteeringEvidence::Acknowledged,
        AdmissionEvidence::Failed(failure) => SteeringEvidence::Failed(failure),
    })
}

/// Whether a turn that ended this way may have been continued by a
/// successor: one a shutdown, a restart or a failure stopped. Whether one
/// was is what saved history says.
fn continued(last: &InvocationSchedulingEvent) -> bool {
    matches!(
        last.stage,
        InvocationStage::Cancelled | InvocationStage::Settled
    ) && (last.cause.leaves_work_owed() || last.cause.stopped_by_failure())
}

/// How the saved turn of `record` ended, for somebody who asks again.
pub(super) fn saved_result(record: &InvocationRecord) -> Result<ExecutionOutcome, AgentError> {
    let cancelled = record
        .scheduling
        .last()
        .is_some_and(|last| last.stage == InvocationStage::Cancelled);
    let unknown = if cancelled {
        AgentError::Closed
    } else {
        AgentError::SubmissionUnresolved
    };
    record.result.clone().unwrap_or(Err(unknown))
}

/// The receipt of the turn that last continued `input`'s owed turn, through
/// its chain of successors ([`Resumption`]); `None` while none is saved.
async fn successor_receipt(
    manager: &SessionManager,
    receipts: &HashMap<ExecutionId, SubmissionReceipt>,
    input: &ExecutionRequest,
) -> Option<Result<SteeringDelivery, AgentError>> {
    let snapshot = manager.snapshot().await?;
    let mut id = input.execution_id.clone();
    loop {
        let next = resumed_turn_id(&snapshot.invocations, &id)?;
        let queued = |result, evidence| {
            Ok(SteeringDelivery::Queued(QueueAdmission::new(
                QueuedInvocation::new(input.execution_id.clone(), result),
                evidence,
            )))
        };
        let record = snapshot
            .invocations
            .iter()
            .find(|record| record.request.execution_id == next)?;
        // Followed only while a later successor is saved: the newest one
        // answers, however it ended, and an older link's receipt does not.
        if resumed_turn_id(&snapshot.invocations, &next).is_some() {
            id = next;
            continue;
        }
        if let Some(SubmissionReceipt::Queued { result, evidence }) = receipts.get(&next) {
            return Some(queued(result.clone(), evidence.clone()));
        }
        let settled = Settled::of(manager, &next, saved_result(record)).await;
        let (_, receiver) = watch::channel(Some(settled));
        return Some(
            admission_evidence(&record.acknowledgement)
                .and_then(|evidence| queued(receiver, evidence)),
        );
    }
}

pub(super) async fn recover(
    manager: &SessionManager,
    receipts: &HashMap<ExecutionId, SubmissionReceipt>,
    input: &ExecutionRequest,
    submitter: &Submitter,
    mode: SubmissionMode,
) -> Option<Result<SteeringDelivery, AgentError>> {
    let record = manager.submission(&input.execution_id).await?;
    // A retry under a different initiation is a different submission, the
    // same as one from a different actor.
    if record.request != *input
        || record.actor != submitter.context
        || record.initiation != submitter.initiation
        || record.host_facts != submitter.host_facts
        || record.submission != mode
    {
        return Some(Err(AgentError::SubmissionConflict));
    }
    let queued = |result, evidence| {
        Ok(SteeringDelivery::Queued(QueueAdmission::new(
            QueuedInvocation::new(input.execution_id.clone(), result),
            evidence,
        )))
    };
    // Owed work continues in a successor: a retry answers as that turn
    // does, even while the original's own receipt is still held
    // (`a_retry_of_a_resumed_turn_answers_as_its_successor`).
    if record.scheduling.last().is_some_and(continued) {
        if let Some(answer) = successor_receipt(manager, receipts, input).await {
            return Some(answer);
        }
    }
    if let Some(receipt) = receipts.get(&input.execution_id) {
        return Some(match receipt {
            SubmissionReceipt::Queued { result, evidence } => {
                queued(result.clone(), evidence.clone())
            }
            SubmissionReceipt::Steering(result) => result
                .clone()
                .map(|(target, evidence)| SteeringDelivery::Injected { target, evidence }),
        });
    }
    // Restored evidence is a receipt, never an instruction to replay provider work.
    let has_result = record.result.is_some();
    let result = match record.scheduling.last() {
        Some(event) if event.stage == InvocationStage::Injected => {
            // Provider acceptance is authoritative for delivery. A later local
            // stop or evidence failure cannot turn confirmed injection into a
            // retryable provider operation.
            return Some(event.target.clone().map_or_else(
                || Err(AgentError::SubmissionUnresolved),
                |target| {
                    steering_evidence(&record.acknowledgement)
                        .map(|evidence| SteeringDelivery::Injected { target, evidence })
                },
            ));
        }
        Some(event)
            if matches!(
                event.stage,
                InvocationStage::Cancelled | InvocationStage::Settled
            ) || (event.stage == InvocationStage::Running && has_result) =>
        {
            saved_result(&record)
        }
        _ => return Some(Err(AgentError::SubmissionUnresolved)),
    };
    if mode == SubmissionMode::Steering
        && has_result
        && !record
            .scheduling
            .iter()
            .any(|event| event.stage == InvocationStage::Running)
    {
        return Some(Err(result
            .err()
            .unwrap_or(AgentError::SubmissionUnresolved)));
    }
    let settled = Settled::of(manager, &input.execution_id, result).await;
    let (_, receiver) = watch::channel(Some(settled));
    Some(
        admission_evidence(&record.acknowledgement).and_then(|evidence| queued(receiver, evidence)),
    )
}
