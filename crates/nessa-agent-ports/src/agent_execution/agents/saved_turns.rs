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
use super::saved_resumption::canonical_successors;
use super::AgentError;
use crate::agent_execution::{
    executions::ExecutionUpdate,
    permissions::ActionContext,
    providers::ExecutionReportSource,
    sessions::{InvocationRecord, InvocationSchedulingEvent, SessionSnapshot},
};
use nessa_agent_core::{
    fate::{Applied, Cause, Contradiction, Fate, Outcome, Owing, Sent, Stands, Step},
    messages::Messages,
};
use nessa_agent_domain::agent_execution::executions::{
    ExecutionId, ExecutionOutcome, InvocationStage, QueueMutation, SchedulingCause, SubmissionMode,
};
use std::collections::{BTreeSet, HashSet};

/// Whether the provider had been given the turn as a turn of its own.
pub fn dispatched(record: &InvocationRecord) -> bool {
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
        SubmissionMode::Steering if steered_into => Sent::IntoRunningTurn,
        SubmissionMode::Queued | SubmissionMode::Steering | SubmissionMode::BoundarySteering => {
            Sent::Queued
        }
    }
}

/// The messages the queue took in. A steered one is there because the agent did
/// not take it: only then does the queue get it.
fn queued(snapshot: &SessionSnapshot) -> HashSet<&ExecutionId> {
    snapshot
        .queue_history
        .iter()
        .filter_map(|entry| match &entry.mutation {
            QueueMutation::Admitted { id, .. } => Some(id),
            _ => None,
        })
        .collect()
}

/// The result saved for `record`. A decision already saved about it is judged by
/// this alone, since nothing else decided it then.
fn saved_result(record: &InvocationRecord) -> Option<Outcome> {
    record.result.as_ref().map(outcome)
}

/// The result `record` left, for a turn nothing has been decided about. While
/// that or the ending is still to be saved, an agent that said it had finished
/// is believed. A policy that ended the turn by refusing a tool finished it, so
/// it is never carried on, whatever its result and ending say.
fn believed_result(record: &InvocationRecord) -> Option<Outcome> {
    if record.stopped_by_policy() {
        return Some(Outcome::Finished);
    }
    let left = saved_result(record);
    let whole = left.is_some() && record.ending().is_some();
    if whole || left == Some(Outcome::Finished) {
        return left;
    }
    let failed = matches!(left, Some(Outcome::Failed(_)));
    if failed && record.settles_as_finished() && !stopped_for_good(record) {
        return Some(Outcome::Finished);
    }
    match record.agent_outcome() {
        Some(ExecutionOutcome::Cancelled) if said_finished(record) => Some(Outcome::Finished),
        None => left.or_else(|| reported_failure(record).map(|error| outcome(&Err(error)))),
        Some(ExecutionOutcome::Cancelled) => left,
        Some(_) => Some(Outcome::Finished),
    }
}

fn stopped_for_good(record: &InvocationRecord) -> bool {
    captured_stop(record).is_some_and(|(asked, _)| cause(asked) == Cause::Stopped)
}

/// The failure `record` ended in, from its report while the result is still to
/// be saved. A report that only says the turn was cut is none: what cut it
/// decides then.
pub fn known_failure(record: &InvocationRecord) -> Option<AgentError> {
    match &record.result {
        Some(result) => result.as_ref().err().cloned(),
        None => reported_failure(record),
    }
}

fn reported_failure(record: &InvocationRecord) -> Option<AgentError> {
    let report = record.provider_report.as_ref()?;
    let cut = report.source() == ExecutionReportSource::LocalCancellation
        || matches!(report.provider_result(), Some(Err(AgentError::Closed)))
        || record.agent_outcome().is_some();
    if cut || captured_stop(record).is_some() {
        return None;
    }
    report.clone().into_result().err()
}

fn said_finished(record: &InvocationRecord) -> bool {
    record.events.iter().any(|event| {
        matches!(event.update(), ExecutionUpdate::Finished(outcome) if *outcome != ExecutionOutcome::Cancelled)
    })
}

/// The steps of `record` as a turn that was `sent` so, with its first `edges`
/// scheduling edges read for endings. `queued` is whether the queue took it in.
fn steps(
    sent: Sent,
    queued: bool,
    record: &InvocationRecord,
    result: Option<Outcome>,
    edges: usize,
) -> impl Iterator<Item = Step> + '_ {
    let ran = dispatched(record);
    let steered = sent == Sent::IntoRunningTurn;
    let not_taken = steered && (ran || queued);
    let joined = record
        .scheduling
        .iter()
        .any(|edge| edge.stage == InvocationStage::Injected);
    let stop = captured_stop(record).map(|(asked, _)| asked);
    not_taken
        .then_some(Step::NotTaken)
        .into_iter()
        .chain(ran.then_some(Step::Dispatched))
        .chain(joined.then_some(Step::Joined))
        .chain(stop.map(|stop| Step::StopAsked(cause(stop))))
        .chain(result.map(Step::Result))
        .chain(
            record.scheduling[..edges]
                .iter()
                .filter_map(ending)
                .map(Step::Ended),
        )
}

/// The stop saved for `record` before its ending, and who asked for it: the one that
/// ended a running turn, the one of a turn still waiting in the queue, or one of this
/// turn alone that was accepted while it had not ended.
pub fn captured_stop(
    record: &InvocationRecord,
) -> Option<(SchedulingCause, Option<&ActionContext>)> {
    let running = record
        .local_cancellation
        .as_ref()
        .map(|stop| (stop.cause, stop.actor.as_ref()));
    let waiting = record
        .cancellation_delivery
        .as_ref()
        .filter(|_| record.ending().is_none())
        .map(|decision| (decision.event().cause, decision.event().actor.as_ref()));
    let asked = record
        .stop_asked
        .as_ref()
        .filter(|_| record.ending().is_none())
        .map(|stop| (stop.cause, stop.actor.as_ref()));
    running.or(waiting).or(asked)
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
pub fn stopped_owed(record: &InvocationRecord, through: usize) -> bool {
    let ends = record
        .scheduling
        .get(through)
        .is_some_and(|edge| ending(edge).is_some());
    let mut fate = Fate::new(Sent::Queued, true);
    let folded = steps(
        Sent::Queued,
        true,
        record,
        saved_result(record),
        through + 1,
    )
    .try_for_each(|step| fate.step(step, true));
    ends && folded.is_ok() && matches!(fate.owing(false, false), Some(Owing::Resume { .. }))
}

/// Whether `record` ended with its work owed and no decision against it. A
/// saved successor asks this of the turn it resumes, so how that one had been
/// sent was settled then.
pub fn ended_owed(record: &InvocationRecord) -> bool {
    let last = record.scheduling.len().checked_sub(1);
    record.decline.is_none() && last.is_some_and(|last| stopped_owed(record, last))
}

/// A saved turn whose work is owed.
#[derive(Clone, Copy, Debug)]
pub struct Owed {
    /// Its place in the history.
    pub index: usize,
    /// What would settle it.
    pub owing: Owing,
}

/// The owed turns of `snapshot`, in saved order. `live` is whether this process
/// admitted or is running a turn.
pub fn owed(snapshot: &SessionSnapshot, live: impl Fn(&ExecutionId) -> bool) -> Vec<Owed> {
    owed_among(&snapshot.invocations, &queued(snapshot), live)
}

/// The owed turns of `snapshot` when no process holds one, and the newest turns
/// of the messages that were left unsent for good.
pub fn left(snapshot: &SessionSnapshot) -> (Vec<Owed>, Vec<usize>) {
    let mut read = read(&snapshot.invocations, &queued(snapshot));
    let owed = read.owed(|_| false);
    for turn in &owed {
        read.unsent.remove(&turn.index);
    }
    (owed, read.unsent.into_iter().collect())
}

/// Whether the message of each saved turn is over for good: its newest turn has
/// ended and nothing is owed, by its own steps and by what later messages
/// settled. Linear in the history.
pub fn over(snapshot: &SessionSnapshot) -> Vec<bool> {
    let owed: HashSet<_> = owed(snapshot, |_| false)
        .into_iter()
        .map(|turn| turn.index)
        .collect();
    let successors = canonical_successors(&snapshot.invocations);
    let mut over = vec![false; successors.len()];
    for index in (0..successors.len()).rev() {
        over[index] = match successors[index] {
            Some(successor) => over[successor],
            None => snapshot.invocations[index].ending().is_some() && !owed.contains(&index),
        };
    }
    over
}

fn owed_among(
    history: &[InvocationRecord],
    queued: &HashSet<&ExecutionId>,
    live: impl Fn(&ExecutionId) -> bool,
) -> Vec<Owed> {
    read(history, queued).owed(|index| live(&history[index].request.execution_id))
}

/// What the saved steps of one message say became of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MessageRecord {
    /// `No` when the agent never got the message and never will.
    pub applied: Applied,
    /// Whether the session still owes the message a turn.
    pub owed: bool,
    /// Whether the agent program was given any turn of it.
    pub ran: bool,
    /// How its last turn ended, once it has.
    pub ending: Option<SchedulingCause>,
}

/// One message, folded over every turn of it.
struct Folded {
    newest: usize,
    ran: bool,
    /// `None` when the steps contradict each other.
    fate: Option<Fate>,
}

fn folded(snapshot: &SessionSnapshot, id: &ExecutionId) -> Option<Folded> {
    let history = &snapshot.invocations;
    let place = history
        .iter()
        .position(|record| &record.request.execution_id == id)?;
    let successors = canonical_successors(history);
    let mut before = vec![None; history.len()];
    for (index, successor) in successors.iter().enumerate() {
        if let Some(successor) = successor {
            before[*successor] = Some(index);
        }
    }
    let mut first = place;
    while let Some(earlier) = before[first] {
        first = earlier;
    }
    let queued = queued(snapshot);
    let mut messages = Messages::default();
    let mut index = first;
    let mut known = messages.admit(first, sent(&history[first]), true);
    let mut ran = false;
    loop {
        let next = successors[index];
        ran |= dispatched(&history[index]);
        known = known.and_then(|()| {
            fold(
                &mut messages,
                first,
                &history[index],
                &queued,
                next.is_some(),
            )
        });
        let Some(next) = next else { break };
        known = known.and_then(|()| messages.resume(&first, true));
        index = next;
    }
    Some(Folded {
        newest: index,
        ran,
        fate: known.ok().and_then(|()| messages.fate(&first).copied()),
    })
}

/// What became of the message whose turn is `id`, from that message's own turns
/// alone. `None` when `snapshot` has no such turn. Linear in the history.
pub fn message_record(snapshot: &SessionSnapshot, id: &ExecutionId) -> Option<MessageRecord> {
    let folded = folded(snapshot, id)?;
    let ending = snapshot.invocations[folded.newest].ending();
    Some(MessageRecord {
        applied: folded.fate.map_or(Applied::Unknown, |fate| fate.applied()),
        owed: folded
            .fate
            .is_some_and(|fate| fate.owing(false, false).is_some()),
        ran: folded.ran,
        ending: ending.map(|event| event.cause),
    })
}

/// Where the message that `id` names is, by its own turns alone: the place of its
/// newest turn, and what the saved steps say of it. `id` can be that of any turn of
/// it. A message whose steps contradict each other is over. `live` is whether this
/// process holds a turn. Linear in the history.
pub fn stands(
    snapshot: &SessionSnapshot,
    id: &ExecutionId,
    live: impl Fn(&ExecutionId) -> bool,
) -> Option<(usize, Stands)> {
    let Folded { newest, fate, .. } = folded(snapshot, id)?;
    let held = live(&snapshot.invocations[newest].request.execution_id);
    let over = if held { Stands::Held } else { Stands::Over };
    Some((newest, fate.map_or(over, |fate| fate.stands(held))))
}

struct Read {
    messages: Messages<usize>,
    newest: Vec<usize>,
    unsent: BTreeSet<usize>,
}

impl Read {
    fn owed(&self, live: impl Fn(usize) -> bool) -> Vec<Owed> {
        self.messages
            .owed(|first| live(self.newest[*first]))
            .into_iter()
            .map(|owed| Owed {
                index: self.newest[*owed.id],
                owing: owed.owing,
            })
            .collect()
    }
}

/// Every message that can still matter, by the place of its first turn, for each
/// such place the newest turn of that message, and the newest turns that were
/// left unsent. Messages that can
/// change nothing are let go each time the kept ones have doubled, so what is
/// kept does not grow with the settled ones. Reading is linear in the history.
fn read(history: &[InvocationRecord], queued: &HashSet<&ExecutionId>) -> Read {
    let mut unsent = BTreeSet::new();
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
            .and_then(|()| {
                fold(
                    &mut messages,
                    id,
                    record,
                    queued,
                    successors[index].is_some(),
                )
            })
            .is_err()
        {
            let _already_ended = messages.step(&id, Step::Ended(Cause::Final), true);
        } else if successors[index].is_none()
            && messages.fate(&id).is_some_and(Fate::was_left_unsent)
        {
            unsent.insert(index);
        }
        if messages.kept() > enough {
            messages.release(|id| successors[newest[*id]].is_some());
            enough = 16 + 2 * messages.kept();
        }
    }
    Read {
        messages,
        newest,
        unsent,
    }
}

fn fold(
    messages: &mut Messages<usize>,
    id: usize,
    record: &InvocationRecord,
    queued: &HashSet<&ExecutionId>,
    resumed: bool,
) -> Result<(), Contradiction> {
    let queued = queued.contains(&record.request.execution_id);
    let result = if resumed || record.decline.is_some() {
        saved_result(record)
    } else {
        believed_result(record)
    };
    steps(
        sent(record),
        queued,
        record,
        result,
        record.scheduling.len(),
    )
    .chain(declined(record).then_some(Step::Declined))
    .try_for_each(|step| messages.step(&id, step, true))
}

#[cfg(test)]
#[path = "../../../tests/application/agent_execution/agents/saved_turns.rs"]
mod tests;
