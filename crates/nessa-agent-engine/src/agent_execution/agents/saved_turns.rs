//! Reads saved turns as the steps that [`nessa_agent_core`] decides from.
//!
//! ```text
//! InvocationRecord -> steps -> Fate      one turn alone: was this stop owed?
//! saved history    -> steps -> Messages  what later messages leave owed
//! ```
//!
//! This names what was saved and decides nothing about it. A record whose
//! steps contradict each other is ended, so it is never sent again.
#![deny(missing_docs)]

use super::faults::outcome;
use super::resumption::canonical_successors;
use crate::agent_execution::sessions::{
    InvocationRecord, InvocationSchedulingEvent, SubmissionAcknowledgement,
};
use nessa_agent_core::{
    fate::{Cause, Contradiction, Fate, Owing, Sent, Step},
    messages::Messages,
};
use nessa_agent_domain::agent_execution::executions::{
    ExecutionId, InvocationStage, SchedulingCause, SubmissionMode,
};

/// Whether the provider had been given the turn as a turn of its own.
pub(super) fn dispatched(record: &InvocationRecord) -> bool {
    record
        .scheduling
        .iter()
        .any(|edge| edge.stage == InvocationStage::Running)
}

/// The stop that ends a turn, if this edge is one.
fn ending(edge: &InvocationSchedulingEvent) -> Option<Cause> {
    match edge.stage {
        InvocationStage::Cancelled | InvocationStage::Settled => Some(cause(edge.cause)),
        InvocationStage::Queued | InvocationStage::Running | InvocationStage::Injected => None,
    }
}

/// The domain says which causes leave work owed and which are failures. Any
/// other is final, so a new cause is never sent again by accident.
fn cause(cause: SchedulingCause) -> Cause {
    match cause {
        SchedulingCause::RunnerStopped => Cause::RunnerStopped,
        SchedulingCause::TurnStopped | SchedulingCause::SessionClosed => Cause::Stopped,
        cause if cause.leaves_work_owed() => Cause::Restart,
        cause if cause.stopped_by_failure() => Cause::Failed,
        _ => Cause::Final,
    }
}

fn sent(record: &InvocationRecord) -> Sent {
    let steered_into = record
        .scheduling
        .first()
        .is_some_and(|edge| edge.target.is_some());
    match record.submission {
        SubmissionMode::Immediate => Sent::Immediate,
        SubmissionMode::Steering if steered_into => Sent::IntoRunningTurn,
        SubmissionMode::Queued | SubmissionMode::Steering | SubmissionMode::BoundarySteering => {
            Sent::Queued
        }
    }
}

/// Whether a steered message was put in the queue instead, so the agent did not
/// take it: its receipt was acknowledged without the edge that says it joined.
fn queued_instead(record: &InvocationRecord) -> bool {
    record.acknowledgement == SubmissionAcknowledgement::Acknowledged
        && record
            .scheduling
            .iter()
            .all(|edge| edge.stage != InvocationStage::Injected)
}

/// The steps of `record` as a turn that was `sent` so, with its first `edges`
/// scheduling edges read for endings.
fn steps(sent: Sent, record: &InvocationRecord, edges: usize) -> impl Iterator<Item = Step> + '_ {
    let ran = dispatched(record);
    let steered = sent == Sent::IntoRunningTurn;
    let not_taken = record.cancellation.is_some() || (steered && (ran || queued_instead(record)));
    let joined = record
        .scheduling
        .iter()
        .any(|edge| edge.stage == InvocationStage::Injected);
    let stop = record.local_cancellation.as_ref();
    not_taken
        .then_some(Step::NotTaken)
        .into_iter()
        .chain(ran.then_some(Step::Dispatched))
        .chain(joined.then_some(Step::Joined))
        .chain(stop.map(|stop| Step::StopAsked(cause(stop.cause))))
        .chain(record.result.as_ref().map(|it| Step::Result(outcome(it))))
        .chain(
            record.scheduling[..edges]
                .iter()
                .filter_map(ending)
                .map(Step::Ended),
        )
}

fn declined(record: &InvocationRecord) -> bool {
    let decided = record
        .scheduling
        .last()
        .is_some_and(|edge| edge.cause == SchedulingCause::NotResumed);
    record.decline.is_some() && !decided
}

/// Whether the edge at `through` stopped `record` with its work owed, however
/// the turn had been sent. Loading a saved decision asks this of the stop it
/// followed.
pub(crate) fn stopped_owed(record: &InvocationRecord, through: usize) -> bool {
    stopped_owed_as(Sent::Queued, record, through)
}

/// Whether `record` ended with its work owed and no decision against it, by
/// its own steps alone.
pub(super) fn ended_owed(record: &InvocationRecord) -> bool {
    let last = record.scheduling.len().checked_sub(1);
    record.decline.is_none() && last.is_some_and(|last| stopped_owed_as(sent(record), record, last))
}

fn stopped_owed_as(sent: Sent, record: &InvocationRecord, through: usize) -> bool {
    let ends = record
        .scheduling
        .get(through)
        .is_some_and(|edge| ending(edge).is_some());
    let mut fate = Fate::new(sent, true);
    let folded = steps(sent, record, through + 1).try_for_each(|step| fate.step(step, true));
    ends && folded.is_ok() && matches!(fate.owing(false, false), Some(Owing::Resume { .. }))
}

/// A saved turn whose work is owed.
#[derive(Clone, Copy, Debug)]
pub(super) struct Owed {
    /// Its place in the history.
    pub(super) index: usize,
    /// What would settle it.
    pub(super) owing: Owing,
}

/// The owed turns of `history`, in saved order. `live` is whether this process
/// admitted or is running a turn.
pub(super) fn owed(history: &[InvocationRecord], live: impl Fn(&ExecutionId) -> bool) -> Vec<Owed> {
    let (messages, newest) = read(history);
    messages
        .owed(|first| live(&history[newest[*first]].request.execution_id))
        .into_iter()
        .map(|owed| Owed {
            index: newest[*owed.id],
            owing: owed.owing,
        })
        .collect()
}

/// Every message that can still matter, by the place of its first turn, and
/// for each such place the newest turn of that message. Messages that can
/// change nothing are let go each time the kept ones have doubled, so what is
/// kept does not grow with the settled ones. Reading is linear in the history.
fn read(history: &[InvocationRecord]) -> (Messages<usize>, Vec<usize>) {
    let mut messages = Messages::default();
    let mut first: Vec<_> = (0..history.len()).collect();
    let mut newest = first.clone();
    let successors = canonical_successors(history);
    let mut enough = 16;
    for (index, record) in history.iter().enumerate() {
        let id = first[index];
        let known = if id == index {
            messages.admit(id, sent(record), true)
        } else {
            messages.resume(&id, true)
        };
        newest[id] = index;
        if let Some(successor) = successors[index] {
            first[successor] = id;
        }
        if known
            .and_then(|()| fold(&mut messages, id, record))
            .is_err()
        {
            let _already_ended = messages.step(&id, Step::Ended(Cause::Final), true);
        }
        if messages.kept() > enough {
            messages.release(|id| successors[newest[*id]].is_some());
            enough = 16 + 2 * messages.kept();
        }
    }
    (messages, newest)
}

fn fold(
    messages: &mut Messages<usize>,
    id: usize,
    record: &InvocationRecord,
) -> Result<(), Contradiction> {
    steps(sent(record), record, record.scheduling.len())
        .chain(declined(record).then_some(Step::Declined))
        .try_for_each(|step| messages.step(&id, step, true))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent_execution::{executions::ExecutionRequest, permissions::ActionContext};
    use nessa_agent_domain::agent_execution::{
        executions::{Initiation, InvocationKind},
        prompts::{PromptText, UserMessage},
    };

    fn cancelled(
        id: usize,
        submission: SubmissionMode,
        cause: SchedulingCause,
    ) -> InvocationRecord {
        let steered = submission == SubmissionMode::Steering;
        let edge = |before, stage, cause| InvocationSchedulingEvent {
            kind: if steered {
                InvocationKind::Steering
            } else {
                InvocationKind::Queued
            },
            target: steered.then(|| ExecutionId::new("running").unwrap()),
            before,
            stage,
            cause,
            actor: None,
            steering_failure: None,
            at_ms: None,
        };
        let queued = InvocationStage::Queued;
        InvocationRecord {
            decline: None,
            cancellation_delivery: None,
            resumed_from: None,
            request: ExecutionRequest {
                execution_id: ExecutionId::new(format!("turn-{id}")).unwrap(),
                user_message: UserMessage::text_only(PromptText::new("message").unwrap()),
                estimated_input_tokens: 1,
                reserved_output_tokens: 1,
            },
            submission,
            target_event_offset: None,
            actor: ActionContext::new("user", "surface", "request").unwrap(),
            initiation: Initiation::owner(),
            host_facts: None,
            notes: Vec::new(),
            handoff: None,
            acknowledgement: SubmissionAcknowledgement::Pending,
            events: Vec::new(),
            scheduling: vec![
                edge(None, queued, SchedulingCause::Submitted),
                edge(Some(queued), InvocationStage::Cancelled, cause),
            ],
            cancellation: None,
            local_cancellation: None,
            provider_report: None,
            result: None,
            local_outcome: None,
        }
    }

    #[test]
    fn spec_embed_014_a_saved_decision_about_a_steered_message_still_loads() {
        for cause in [SchedulingCause::Suspended, SchedulingCause::RunnerStopped] {
            let steered = cancelled(0, SubmissionMode::Steering, cause);
            assert!(stopped_owed(&steered, 1));
            assert!(!ended_owed(&steered));
            assert!(owed(&[steered], |_| false).is_empty());
        }
    }

    #[test]
    fn spec_embed_014_every_waiting_message_of_a_long_queue_is_owed() {
        let turn = |id| cancelled(id, SubmissionMode::Queued, SchedulingCause::RunnerStopped);
        let mut history: Vec<_> = (0..500).map(turn).collect();
        let places: Vec<_> = owed(&history, |_| false)
            .iter()
            .map(|it| it.index)
            .collect();
        assert_eq!(places, (0..500).collect::<Vec<_>>());
        history.push(cancelled(
            500,
            SubmissionMode::Queued,
            SchedulingCause::TurnStopped,
        ));
        assert!(owed(&history, |_| false).is_empty());
    }
}
