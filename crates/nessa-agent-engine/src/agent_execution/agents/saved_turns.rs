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
use crate::agent_execution::sessions::{InvocationRecord, InvocationSchedulingEvent};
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

fn cause(cause: SchedulingCause) -> Cause {
    match cause {
        SchedulingCause::Suspended | SchedulingCause::Interrupted => Cause::Restart,
        SchedulingCause::ExecutionFailed | SchedulingCause::DispatchFailed => Cause::Failed,
        SchedulingCause::RunnerStopped => Cause::RunnerStopped,
        SchedulingCause::TurnStopped | SchedulingCause::SessionClosed => Cause::Stopped,
        SchedulingCause::Submitted
        | SchedulingCause::Dispatched
        | SchedulingCause::SteeringInjected
        | SchedulingCause::ExecutionSettled
        | SchedulingCause::Withdrawn
        | SchedulingCause::NotResumed => Cause::Final,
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

/// The steps of `record`, with its endings read up to the edge `through`.
fn steps(record: &InvocationRecord, through: usize) -> impl Iterator<Item = Step> + '_ {
    let ran = dispatched(record);
    let fell_back = ran && sent(record) == Sent::IntoRunningTurn;
    let not_taken = fell_back || record.cancellation.is_some();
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
            record.scheduling[..through]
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

/// Whether `record` had stopped at the edge `through` with its work owed, by
/// its own steps alone.
pub(crate) fn stopped_owed(record: &InvocationRecord, through: usize) -> bool {
    let ends = record
        .scheduling
        .get(through)
        .is_some_and(|edge| ending(edge).is_some());
    let mut fate = Fate::new(sent(record), true);
    let folded = steps(record, through + 1).try_for_each(|step| fate.step(step, true));
    ends && folded.is_ok() && matches!(fate.owing(false, false), Some(Owing::Resume { .. }))
}

/// Whether `record` ended with its work owed and no decision against it, by
/// its own steps alone.
pub(super) fn ended_owed(record: &InvocationRecord) -> bool {
    let last = record.scheduling.len().checked_sub(1);
    record.decline.is_none() && last.is_some_and(|last| stopped_owed(record, last))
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
/// for each such place the newest turn of that message. A message is let go as
/// soon as it can change nothing, so this is linear in the history plus, for
/// each turn, the messages still owed.
fn read(history: &[InvocationRecord]) -> (Messages<usize>, Vec<usize>) {
    let mut messages = Messages::default();
    let mut first: Vec<_> = (0..history.len()).collect();
    let mut newest = first.clone();
    let successors = canonical_successors(history);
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
        messages.release(|id| successors[newest[*id]].is_some());
    }
    (messages, newest)
}

fn fold(
    messages: &mut Messages<usize>,
    id: usize,
    record: &InvocationRecord,
) -> Result<(), Contradiction> {
    steps(record, record.scheduling.len())
        .chain(declined(record).then_some(Step::Declined))
        .try_for_each(|step| messages.step(&id, step, true))
}
