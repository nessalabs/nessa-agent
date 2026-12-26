//! Turns as the queue leaves them in saved history, for tests that build that
//! history without an agent.

use super::{InvocationRecord, InvocationSchedulingEvent, QueueHistoryRecord, SessionChange};
use nessa_agent_domain::agent_execution::executions::{
    InvocationKind, InvocationStage, QueueMutation, SchedulingCause,
};

/// `record` as it is accepted: waiting in the queue, by its own actor.
pub fn waiting(mut record: InvocationRecord) -> InvocationRecord {
    record.scheduling = vec![InvocationSchedulingEvent {
        kind: InvocationKind::Queued,
        target: None,
        before: None,
        stage: InvocationStage::Queued,
        cause: SchedulingCause::Submitted,
        actor: Some(record.actor.clone()),
        steering_failure: None,
        at_ms: None,
    }];
    record
}

/// `record` once it was given to its agent.
pub fn dispatched(record: InvocationRecord) -> InvocationRecord {
    let mut record = waiting(record);
    record.scheduling.push(dispatch_edge());
    record
}

/// `record` once its agent ended it.
pub fn settled(record: InvocationRecord) -> InvocationRecord {
    let mut record = dispatched(record);
    record.scheduling.push(settled_edge());
    record
}

/// The queue's decisions behind the queued turns of `records` that wait or ran.
pub fn queue_history(records: &[InvocationRecord]) -> Vec<QueueHistoryRecord> {
    let decided = |record: &InvocationRecord| {
        let ran = (record.scheduling.iter()).any(|event| event.stage == InvocationStage::Running);
        match record.scheduling.last() {
            Some(event) if event.kind != InvocationKind::Queued => 0,
            Some(_) if ran => 2,
            Some(event) if event.stage == InvocationStage::Queued => 1,
            _ => 0,
        }
    };
    records
        .iter()
        .flat_map(|record| queue_decisions(record).into_iter().take(decided(record)))
        .collect()
}

/// The changes that give a [`waiting`] `record` to its agent.
pub fn dispatch(record: &InvocationRecord) -> Vec<SessionChange> {
    let decisions = queue_decisions(record).into_iter();
    decisions
        .map(SessionChange::QueueDecision)
        .chain([SessionChange::SchedulingTransition {
            execution_id: record.request.execution_id.clone(),
            event: dispatch_edge(),
        }])
        .collect()
}

/// The change that ends `record`'s place in the queue after its result.
pub fn settle(record: &InvocationRecord) -> SessionChange {
    SessionChange::SchedulingTransition {
        execution_id: record.request.execution_id.clone(),
        event: settled_edge(),
    }
}

fn queue_decisions(record: &InvocationRecord) -> [QueueHistoryRecord; 2] {
    let id = record.request.execution_id.clone();
    [
        QueueHistoryRecord {
            mutation: QueueMutation::Admitted {
                id: id.clone(),
                kind: InvocationKind::Queued,
            },
            actor: Some(record.actor.clone()),
            scheduling_length: Some(1),
        },
        QueueHistoryRecord {
            mutation: QueueMutation::Selected { id },
            actor: None,
            scheduling_length: Some(1),
        },
    ]
}

fn settled_edge() -> InvocationSchedulingEvent {
    InvocationSchedulingEvent {
        before: Some(InvocationStage::Running),
        stage: InvocationStage::Settled,
        cause: SchedulingCause::ExecutionSettled,
        ..dispatch_edge()
    }
}

fn dispatch_edge() -> InvocationSchedulingEvent {
    InvocationSchedulingEvent {
        kind: InvocationKind::Queued,
        target: None,
        before: Some(InvocationStage::Queued),
        stage: InvocationStage::Running,
        cause: SchedulingCause::Dispatched,
        actor: None,
        steering_failure: None,
        at_ms: None,
    }
}
