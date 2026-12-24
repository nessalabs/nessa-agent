//! Continues turns that a restart, the host's own shutdown, or a failure a
//! retry can fix cut off.
//!
//! ```text
//! host opens the Agent again -> owed_turns -> OwedTurn per cut-off turn
//! host checks who may resume it -> resume_turn
//!     |-> cut off (no ending, nothing running it): record its ending
//!     |-> derived successor id (Resumption) -> accept_work as an ordinary queued turn
//!     '-> TurnResumed audit: Continued { successor } | Exhausted
//! ```
//!
//! The saved history alone decides what is owed. A turn is owed when its last
//! scheduling edge is a cancellation whose cause leaves work owed
//! ([`SchedulingCause::leaves_work_owed`]); when a failure ended it and its
//! retained error is one a retry can fix ([`AgentError::leaves_work_owed`]),
//! its own failure or the runner's that stopped behind another's; or when it
//! is still Queued or Running with nothing in this process running it, and what
//! was saved of it says it was cut off or failed so. A turn the agent finished
//! is not owed: [`Agent::prepare`] saves its result and ending. Nor is one a
//! policy stopped by refusing a tool, once that refusal is saved. In each case no successor has been saved for it yet. A person's
//! stop or a session close captured on that unfinished turn is owed only so
//! the missing scheduling edge can be recorded; it is not continued. Nessa
//! never re-runs a tool: the successor gives the model a notice and the
//! original request, and the model checks what is done and carries on, or
//! says it is finished.
#![deny(missing_docs)]

use super::agent::told_two_endings;
use super::scheduling::Scheduler;
use super::{Agent, AgentError, QueueAdmission};
use crate::application::agent_execution::caller_wake::{contain_caller_wake, CallerWaiter};
use crate::application::agent_execution::{
    executions::{
        ExecutionAuditRecord, ExecutionRequest, ExecutionUpdate, Submitter, TurnResumption,
        TurnResumptionRecord,
    },
    permissions::ActionContext,
    providers::{ApprovalMode, ExecutionReportSource},
    sessions::{
        InvocationRecord, InvocationSchedulingEvent, NoteCandidates, SessionManager, StorageError,
    },
};
use crate::domain::agent_execution::{
    executions::{
        ExecutionId, ExecutionOutcome, Initiation, InvocationKind, InvocationStage, Resumption,
        SchedulingCause, SchedulingInitiator, SchedulingTransition, SubmissionMode,
    },
    prompts::{PromptText, UserMessage},
};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use tokio::sync::{watch, MutexGuard};

type DeclineResult = watch::Receiver<Option<Result<(), AgentError>>>;
#[derive(Default)]
pub(super) struct DeclineAttempts(Arc<Mutex<HashMap<ExecutionId, DeclineResult>>>);
struct DeclineFlight {
    attempts: Arc<Mutex<HashMap<ExecutionId, DeclineResult>>>,
    execution: ExecutionId,
}
impl Drop for DeclineFlight {
    fn drop(&mut self) {
        self.attempts
            .lock()
            .expect("decline attempts")
            .remove(&self.execution);
    }
}

/// Opens the successor of a turn the provider had been given.
const CUT_OFF_NOTICE: &str = "[Nessa restarted while you were working on this request, so your \
last turn was cut off before it finished. Some of it may already be done: check the current \
state before repeating any step, then carry on. If the work is already finished, say so and \
stop.]\n\nThe request was:\n\n";
/// Opens the successor of a turn that never reached the provider.
const UNSENT_NOTICE: &str = "[Nessa restarted before this message reached you, so it is sent \
again now. Check the current state first: earlier work may have changed it.]\n\n";
/// Opens the successor of a turn the provider failed while working on it.
const FAILED_NOTICE: &str = "[Your last turn on this request ended early because the agent \
failed, so it is sent again now. Some of it may already be done: check the current state before \
repeating any step, then carry on. If the work is already finished, say so and stop.]\n\nThe \
request was:\n\n";
/// Opens the successor of a turn a failure kept from reaching the provider.
const HELD_NOTICE: &str = "[This message did not reach you because the agent failed before it \
could, so it is sent again now. Check the current state first: earlier work may have changed \
it.]\n\n";

/// One turn whose work is owed, as [`Agent::owed_turns`] found it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwedTurn {
    index: usize,
    execution_id: ExecutionId,
    submitted_by: ActionContext,
    initiation: Initiation,
    dispatched: bool,
}

enum OwedDecision {
    Resume(Option<ActionContext>),
    PrepareDecline,
}

struct OwedSettlement {
    record: InvocationRecord,
    cause: SchedulingCause,
    saved: Result<(), StorageError>,
}

/// A real local decision is audited even when its persistence is uncertain.
/// Neither failure stands in for the other, or authorizes another decision.
fn decision_evidence(
    saved: Result<(), StorageError>,
    audited: Result<(), AgentError>,
) -> Result<(), AgentError> {
    match (saved, audited) {
        (Ok(()), audit) => audit,
        (Err(error), Ok(())) => Err(AgentError::Storage(error)),
        (Err(error), Err(audit)) => Err(AgentError::MultipleOperationFailures {
            first_error: Box::new(AgentError::Storage(error)),
            subsequent_error: Box::new(audit),
        }),
    }
}
impl OwedTurn {
    /// The turn that was cut off.
    pub fn execution_id(&self) -> &ExecutionId {
        &self.execution_id
    }
    /// Who submitted it: the successor is submitted under the same caller.
    pub fn submitted_by(&self) -> &ActionContext {
        &self.submitted_by
    }
    /// Whether the owner or a share grant started it. A host resumes a
    /// grant's turn only while that grant still holds.
    pub fn initiation(&self) -> &Initiation {
        &self.initiation
    }
    /// Whether the provider had been given the turn before it stopped.
    pub fn dispatched(&self) -> bool {
        self.dispatched
    }
}

/// What [`Agent::resume_turn`] did.
pub enum Resumed {
    /// A successor turn is queued; its receipt settles when it does.
    Continued(QueueAdmission),
    /// A successor turn is queued, and its [`TurnResumption::Continued`]
    /// record could not be saved. The successor runs regardless: the host
    /// still watches its receipt, and reports `error`.
    ContinuedUnaudited {
        /// The successor's receipt.
        admission: QueueAdmission,
        /// Why the audit record was not saved.
        error: AgentError,
    },
    /// The turn was cut off [`Resumption::MAX_RESUMES`] times running and is
    /// left ended.
    Exhausted,
    /// The turn is no longer owed: it was resumed already, or is running here.
    NotOwed,
}

/// The exact canonical successor already saved for `execution`, if any.
/// The SDK owner's saved resumption admission, forward queued admission,
/// a recorded owed stop, identity, caller,
/// initiation and the continuation request must agree. This
/// reads a relationship, not runtime completion or permission to resume; later
/// person input cannot erase an acknowledged successor. Use [`owed_turn_ids`]
/// for historical resumption eligibility and [`Agent::unsettled_execution_ids`]
/// for unfinished work admitted by a live Agent.
pub fn resumed_turn_id(
    history: &[InvocationRecord],
    execution: &ExecutionId,
) -> Option<ExecutionId> {
    let positions = positions(history);
    canonical_successor(history, *positions.get(execution)?, &positions).cloned()
}

fn positions(history: &[InvocationRecord]) -> HashMap<&ExecutionId, usize> {
    history
        .iter()
        .enumerate()
        .map(|(index, record)| (&record.request.execution_id, index))
        .collect()
}

/// The same saved relationship decides observation and owed supersession.
/// Inferring a cut-off is enough to propose a resume, never to prove that its
/// successor was admitted: resume records that stop before saving queued work.
fn canonical_successor<'a>(
    history: &'a [InvocationRecord],
    index: usize,
    positions: &HashMap<&ExecutionId, usize>,
) -> Option<&'a ExecutionId> {
    let record = &history[index];
    let execution = &record.request.execution_id;
    let next = Resumption::of(execution).successor()?;
    let successor_index = *positions.get(&next)?;
    if successor_index <= index {
        return None;
    }
    let Stop::Recorded(edge) = owed(record, false, false, &|_| false, false)? else {
        return None;
    };
    let successor = &history[successor_index];
    matches_resumption_admission(record, successor, edge.cause)
        .then_some(&successor.request.execution_id)
}

fn matches_resumption_admission(
    source: &InvocationRecord,
    successor: &InvocationRecord,
    cause: SchedulingCause,
) -> bool {
    successor.resumed_from.as_ref() == Some(&source.request.execution_id)
        && successor.submission == SubmissionMode::Queued
        && successor.actor == source.actor
        && successor.initiation == source.initiation
        && Resumption::of(&source.request.execution_id)
            .successor()
            .is_some_and(|next| {
                successor_request(source, cause, next)
                    .is_ok_and(|request| request == successor.request)
            })
}

/// Validate the retained admission fact, independently of whether its source
/// is still owed today. The persistence owner supplies only a preceding source.
pub(crate) fn validate_saved_resumption(
    successor: &InvocationRecord,
    source: Option<&InvocationRecord>,
) -> Result<(), StorageError> {
    if successor.resumed_from.is_none() {
        return Ok(());
    }
    if source.is_some_and(|source| {
        source.submission != SubmissionMode::Immediate
            && source.scheduling.iter().any(|edge| {
                recorded_resume_stop(source, edge, false)
                    && matches_resumption_admission(source, successor, edge.cause)
            })
    }) {
        Ok(())
    } else {
        Err(StorageError::Corrupt(
            "resumption origin does not match a preceding resumable admission".into(),
        ))
    }
}

/// Exact saved turns whose work is owed when no local execution owns it.
/// This is the historical counterpart of [`Agent::owed_turns`], sharing its
/// supersession rules. It grants no permission or instruction to resume. An
/// exhausted chain remains owed until the host declines it; a running final
/// attempt is therefore still an exact Stop target.
pub fn owed_turn_ids(history: &[InvocationRecord]) -> Vec<ExecutionId> {
    let read = OwedHistory::new(history, |_| false);
    (0..history.len())
        .filter(|index| read.at(*index).is_some())
        .map(|index| history[index].request.execution_id.clone())
        .collect()
}

struct OwedHistory<'a, F> {
    history: &'a [InvocationRecord],
    resumed: HashSet<&'a ExecutionId>,
    newest_final: Option<usize>,
    newest_message: Option<usize>,
    usage_limit_hold: Option<usize>,
    live: F,
}
impl<'a, F: Fn(&ExecutionId) -> bool> OwedHistory<'a, F> {
    fn new(history: &'a [InvocationRecord], live: F) -> Self {
        let positions = positions(history);
        let resumed = history
            .iter()
            .enumerate()
            .filter(|(index, _)| canonical_successor(history, *index, &positions).is_some())
            .map(|(_, record)| &record.request.execution_id)
            .collect();
        let newest_final = history
            .iter()
            .rposition(|record| ended_for_good(record, &resumed, &live));
        let usage_limit_hold = newest_final.filter(|&root| {
            let mut current = root;
            while let Some(next) = canonical_successor(history, current, &positions)
                .and_then(|execution| positions.get(execution))
                .copied()
            {
                current = next;
            }
            // A continuation keeps the original queue position. Its limit
            // also holds the tail saved before that successor was admitted.
            usage_limit_blocks_resume(&history[current])
        });
        let newest_message = history.iter().rposition(|record| {
            record.submission != SubmissionMode::Immediate && record.resumed_from.is_none()
        });
        Self {
            history,
            resumed,
            newest_final,
            newest_message,
            usage_limit_hold,
            live,
        }
    }
    fn at(&self, index: usize) -> Option<Stop> {
        let record = &self.history[index];
        if record.stopped_by_policy() {
            return None;
        }
        let retry_moved_past = record.resumed_from.is_some() && self.newest_message > Some(index);
        owed(
            record,
            self.resumed.contains(&record.request.execution_id),
            self.newest_final > Some(index) || retry_moved_past,
            &self.live,
            self.usage_limit_hold.is_some_and(|held| index > held),
        )
    }
    fn turns(&self) -> Vec<OwedTurn> {
        self.history
            .iter()
            .enumerate()
            .filter_map(|(index, record)| {
                self.at(index).map(|_| OwedTurn {
                    index,
                    execution_id: record.request.execution_id.clone(),
                    submitted_by: record.actor.clone(),
                    initiation: record.initiation.clone(),
                    dispatched: dispatched(record),
                })
            })
            .collect()
    }
}

/// How an owed turn stands in saved history.
enum Stop {
    /// Its last edge is this owed cancellation, or this failure.
    Recorded(InvocationSchedulingEvent),
    /// Still Queued or Running: the process that ran it ended before saving
    /// how it ended. Resuming records that ending first.
    CutOff { edge: InvocationSchedulingEvent },
}

/// Whether `record` is owed, and how it stopped. `resumed` means the SDK's
/// canonical relationship is saved; `superseded` whether a later turn ended
/// for good or is this process's own work (`OwedHistory`), or, for a successor, whether any
/// message was saved after it ([`Agent::owed_turns`]); `live` whether this
/// process admitted or is running `id`. A failure is owed only while nothing
/// came after it: a person who sent the next message moved on, and so did one
/// who stopped it.
fn owed(
    record: &InvocationRecord,
    resumed: bool,
    superseded: bool,
    live: &impl Fn(&ExecutionId) -> bool,
    hold_runner_stopped: bool,
) -> Option<Stop> {
    let id = &record.request.execution_id;
    if record.decline.is_some() {
        return None;
    }
    if record.submission == SubmissionMode::Immediate || resumed {
        return None;
    }
    if given_to_a_running_turn(record) {
        return None;
    }
    let last = record.scheduling.last()?;
    let stop = match last.stage {
        InvocationStage::Cancelled | InvocationStage::Settled
            if recorded_resume_stop(record, last, superseded) =>
        {
            Some(Stop::Recorded(last.clone()))
        }
        InvocationStage::Queued | InvocationStage::Running if !live(id) => {
            let edge = missing_ending(record, last)?;
            (recorded_resume_stop(record, &edge, superseded)
                || completes_without_successor(edge.cause))
            .then_some(Stop::CutOff { edge })
        }
        _ => None,
    };
    match stop {
        // The newest turn that ran ended in a usage limit. A turn the runner
        // stopped behind it is not sent again before that window resets.
        Some(Stop::Recorded(edge) | Stop::CutOff { edge })
            if hold_runner_stopped && edge.cause == SchedulingCause::RunnerStopped =>
        {
            None
        }
        other => other,
    }
}

/// The ending a turn that no process holds was never given. A captured stop is
/// saved with the result, so a cancelled result without one is the agent's own
/// answer. A cancelled report alone does not say who asked for it, and the turn
/// is read as cut off.
fn missing_ending(
    record: &InvocationRecord,
    last: &InvocationSchedulingEvent,
) -> Option<InvocationSchedulingEvent> {
    if last.stage == InvocationStage::Queued && record.result.is_some() {
        return None;
    }
    let (stage, cause, actor) = match &record.local_cancellation {
        Some(stop) => (InvocationStage::Cancelled, stop.cause, stop.actor.clone()),
        None => {
            let (stage, cause) = match (record.known_outcome(), &record.result) {
                (Some(ExecutionOutcome::Cancelled) | None, None) => {
                    (InvocationStage::Cancelled, SchedulingCause::Interrupted)
                }
                (Some(_), _) => (InvocationStage::Settled, SchedulingCause::ExecutionSettled),
                (None, Some(_)) => (InvocationStage::Settled, SchedulingCause::ExecutionFailed),
            };
            (stage, cause, None)
        }
    };
    let transition = SchedulingTransition::new(
        last.kind,
        last.target.clone(),
        Some(last.stage),
        stage,
        cause,
        if actor.is_some() {
            SchedulingInitiator::Caller
        } else {
            SchedulingInitiator::Automatic
        },
    )
    .ok()?;
    Some(InvocationSchedulingEvent {
        kind: transition.kind(),
        target: transition.target().cloned(),
        before: transition.before(),
        stage: transition.stage(),
        cause: transition.cause(),
        actor,
        steering_failure: None,
        at_ms: None,
    })
}

/// The result the running agent would have saved from the agent's report and
/// last event. `None` while they leave open how the turn ended: nothing was
/// said, or only that the turn was cut, which a stop nobody saved can explain.
fn missing_result(record: &InvocationRecord) -> Option<Result<ExecutionOutcome, AgentError>> {
    if record.result.is_some() || record.local_cancellation.is_some() {
        return None;
    }
    let reported = record.events.iter().find_map(|event| match event.update() {
        ExecutionUpdate::Finished(reported) => Some(*reported),
        _ => None,
    });
    let cut = !record.stopped_by_policy()
        && record.provider_report.as_ref().is_none_or(|report| {
            report.source() == ExecutionReportSource::LocalCancellation
                || matches!(
                    report.provider_result(),
                    Some(Ok(ExecutionOutcome::Cancelled) | Err(AgentError::Closed))
                )
        });
    if cut && matches!(reported, None | Some(ExecutionOutcome::Cancelled)) {
        return None;
    }
    let Some(report) = &record.provider_report else {
        return reported.map(Ok);
    };
    let settled = report.clone().into_result();
    let conflict = reported
        .zip(report.provider_result())
        .and_then(|(reported, answered)| told_two_endings(reported, answered));
    Some(match conflict {
        Some(error) => Err(AgentError::ExecutionObservation {
            error: Box::new(error),
            execution_result: Some(Box::new(settled)),
        }
        .bounded()),
        None => settled,
    })
}

/// Save what an earlier process left unsaved about the turns it ran, before
/// anything reads them: the result the agent's report gives, then the ending
/// of each turn that owes no work. An owed turn's ending is saved when it is
/// resumed or declined.
pub(super) async fn settle_abandoned_turns(manager: &SessionManager) -> Result<(), StorageError> {
    let results: Vec<_> = manager
        .read_invocations(|history| {
            abandoned(history)
                .filter_map(|(index, record, _)| Some((index, missing_result(record)?)))
                .collect()
        })
        .await;
    for (index, result) in results {
        kept_or_skipped(manager.finish(index, result).await)?;
    }
    let endings: Vec<_> = manager
        .read_invocations(|history| {
            let read = OwedHistory::new(history, |_| false);
            abandoned(history)
                .filter(|(index, _, _)| read.at(*index).is_none())
                .filter_map(|(index, record, last)| Some((index, missing_ending(record, last)?)))
                .collect()
        })
        .await;
    for (index, ending) in endings {
        kept_or_skipped(manager.record_scheduling(index, ending).await)?;
    }
    Ok(())
}

/// A turn whose saved facts refuse the ending stays as it was saved. One such
/// turn must not keep its whole conversation from opening.
fn kept_or_skipped(saved: Result<(), StorageError>) -> Result<(), StorageError> {
    match saved {
        Err(StorageError::Corrupt(error)) => {
            tracing::warn!(%error, "an abandoned turn could not be ended");
            Ok(())
        }
        saved => saved,
    }
}

fn abandoned(
    history: &[InvocationRecord],
) -> impl Iterator<Item = (usize, &InvocationRecord, &InvocationSchedulingEvent)> {
    history.iter().enumerate().filter_map(|(index, record)| {
        let last = record.scheduling.last()?;
        (last.stage == InvocationStage::Running && record.decline.is_none())
            .then_some((index, record, last))
    })
}

/// Whether a turn in `history` still says it runs. No turn does once an Agent
/// has opened the history and settled or resumed what an earlier process left.
pub fn has_unended_turn(history: &[InvocationRecord]) -> bool {
    abandoned(history).next().is_some()
}

fn recorded_resume_stop(
    record: &InvocationRecord,
    edge: &InvocationSchedulingEvent,
    superseded: bool,
) -> bool {
    (edge.stage == InvocationStage::Cancelled && edge.cause.leaves_work_owed())
        || (matches!(
            edge.stage,
            InvocationStage::Cancelled | InvocationStage::Settled
        ) && edge.cause.stopped_by_failure()
            && !superseded
            && failure_owed(record))
}

/// Shared saved-history eligibility for an original decline preparation.
pub(crate) fn decline_stop_is_owed(
    record: &InvocationRecord,
    edge: &InvocationSchedulingEvent,
) -> bool {
    recorded_resume_stop(record, edge, false)
}

/// Whether `record` is a turn that moved past every failure before it: one
/// that ran, however it ended, or that ended for good or this process
/// admitted (it is not owed and was not resumed). A turn that only waited
/// behind a failure and was stopped with it has not. A steering message
/// belongs to the turn it steered, and a successor carries on the host's
/// resume rather than a person's next step, so neither counts.
fn ended_for_good(
    record: &InvocationRecord,
    resumed: &HashSet<&ExecutionId>,
    live: &impl Fn(&ExecutionId) -> bool,
) -> bool {
    record.submission != SubmissionMode::Immediate
        && record.resumed_from.is_none()
        && (dispatched(record)
            || (!resumed.contains(&record.request.execution_id)
                && owed(record, false, false, live, false).is_none()))
}

/// Whether a turn that a failure ended still owes its work: no stop but the
/// runner's was asked for it, and it has no result, or a cancelled one, or
/// an error a retry can fix ([`AgentError::leaves_work_owed`]). A turn the
/// provider finished or refused, and one a person stopped, is not owed.
fn usage_limit_blocks_resume(record: &InvocationRecord) -> bool {
    record.result.as_ref().is_some_and(|result| {
        result
            .as_ref()
            .is_err_and(AgentError::blocks_immediate_resume)
    })
}

fn failure_owed(record: &InvocationRecord) -> bool {
    let stopped_by_others = record
        .local_cancellation
        .as_ref()
        .is_some_and(|stop| stop.cause != SchedulingCause::RunnerStopped);
    !stopped_by_others
        && match &record.result {
            None | Some(Ok(ExecutionOutcome::Cancelled)) => true,
            Some(Ok(_)) => false,
            Some(Err(error)) => error.leaves_work_owed(),
        }
}

/// The host's decision not to resume a turn whose last edge is `owed`, an
/// owed cancellation or a failure a retry can fix, made by `actor`.
/// A captured stop that ends the turn. Recording its scheduling edge finishes
/// it. A successor would undo the stop.
fn completes_without_successor(cause: SchedulingCause) -> bool {
    matches!(
        cause,
        SchedulingCause::TurnStopped | SchedulingCause::SessionClosed
    )
}

fn not_resumed(
    owed: &InvocationSchedulingEvent,
    actor: ActionContext,
) -> Result<InvocationSchedulingEvent, AgentError> {
    let transition = SchedulingTransition::new(
        owed.kind,
        owed.target.clone(),
        Some(owed.stage),
        InvocationStage::Cancelled,
        SchedulingCause::NotResumed,
        SchedulingInitiator::Caller,
    )
    .map_err(|error| AgentError::InvalidInput(error.to_string()))?;
    Ok(InvocationSchedulingEvent {
        kind: transition.kind(),
        target: transition.target().cloned(),
        before: transition.before(),
        stage: transition.stage(),
        cause: transition.cause(),
        actor: Some(actor),
        steering_failure: None,
        at_ms: None,
    })
}

/// A message steered into a running turn that never ran as a turn of its
/// own. The agent may hold it whatever its record says, so it is never sent
/// again (MIDTURN-007). One that fell back to the queue and then ran is a
/// turn like any other.
fn given_to_a_running_turn(record: &InvocationRecord) -> bool {
    record.submission == SubmissionMode::Steering
        && record
            .scheduling
            .first()
            .is_some_and(|edge| edge.target.is_some())
        && !dispatched(record)
}

fn dispatched(record: &InvocationRecord) -> bool {
    record
        .scheduling
        .iter()
        .any(|edge| edge.stage == InvocationStage::Running)
}

/// The notices a successor's text may open with, and whether each says the
/// provider had been given the request.
const NOTICES: [(&str, bool); 4] = [
    (CUT_OFF_NOTICE, true),
    (FAILED_NOTICE, true),
    (UNSENT_NOTICE, false),
    (HELD_NOTICE, false),
];

/// What a person asked for in `record`: its own text, or for a successor
/// turn, the original request without the notice written for the model.
/// A person's view shows this, so the notice never reads as their message
/// (`a_turn_the_provider_failed_is_sent_again_after_its_backoff`, and
/// `a_turn_owed_behind_a_pending_mode_change_is_resumed_once_it_settles` for
/// its queued preview). `None` when the turn is
/// not a successor: its text is the person's as it is.
pub fn resumed_request(record: &InvocationRecord) -> Option<&str> {
    if Resumption::of(&record.request.execution_id).attempt() == 0 {
        return None;
    }
    let mut request = record.request.user_message.text_str();
    while let Some(rest) = NOTICES
        .into_iter()
        .find_map(|(notice, _)| request.strip_prefix(notice))
    {
        request = rest;
    }
    Some(request)
}

/// The successor's request: a notice, then the original message. The images
/// of a turn the provider was given are left out, since the model has seen
/// them; a turn it never had is sent whole.
fn successor_request(
    record: &InvocationRecord,
    cause: SchedulingCause,
    successor: ExecutionId,
) -> Result<ExecutionRequest, AgentError> {
    let original = &record.request.user_message;
    // A successor's own text opens with its notice: the next one replaces
    // it rather than stacking on it, and says the provider had the request
    // when an earlier turn in the chain reached it.
    let mut request = original.text_str();
    let mut dispatched = dispatched(record);
    while let Some((rest, reached)) = NOTICES
        .into_iter()
        .find_map(|(notice, reached)| request.strip_prefix(notice).map(|rest| (rest, reached)))
    {
        request = rest;
        dispatched |= reached;
    }
    let notice = match (dispatched, cause.stopped_by_failure()) {
        (true, false) => CUT_OFF_NOTICE,
        (false, false) => UNSENT_NOTICE,
        (true, true) => FAILED_NOTICE,
        (false, true) => HELD_NOTICE,
    };
    let room = ExecutionRequest::MAX_MESSAGE_BYTES - notice.len();
    let mut end = request.len().min(room);
    while !request.is_char_boundary(end) {
        end -= 1;
    }
    let text = PromptText::new(format!("{notice}{}", &request[..end]))
        .map_err(|error| AgentError::InvalidInput(error.to_string()))?;
    let images = if dispatched {
        Vec::new()
    } else {
        original.images().to_vec()
    };
    let message = UserMessage::new(
        Some(text),
        images,
        original.files().to_vec(),
        original.uploads().to_vec(),
    )
    .map_err(|error| AgentError::InvalidInput(error.to_string()))?
    .sent_by(original.sender().clone());
    Ok(ExecutionRequest {
        execution_id: successor,
        user_message: message,
        estimated_input_tokens: record.request.estimated_input_tokens,
        reserved_output_tokens: record.request.reserved_output_tokens,
    })
}

impl Agent {
    /// Every turn in this conversation's saved history whose work is owed —
    /// cut off by a restart, stopped by the host's own shutdown
    /// ([`Self::suspend`]), or ended by a failure a retry can fix — and not
    /// yet resumed, in saved order. Turns this Agent has queued or is running
    /// are never owed; one it ended with such a failure is. Read-only:
    /// nothing is recorded until [`Self::resume_turn`].
    pub async fn owed_turns(&self) -> Vec<OwedTurn> {
        let scheduler = self.inner.scheduler.lock().await;
        let active = self.inner.lifecycle.active();
        let live = |id: &ExecutionId| scheduler.has_receipt(id) || active.as_ref() == Some(id);
        self.inner
            .manager
            .read_invocations(|history| OwedHistory::new(history, live).turns())
            .await
    }

    /// Whether every turn this Agent admitted has settled: none is queued,
    /// and none is running, from the queue or invoked directly. A queued turn
    /// leaves the queue only while the runner holds the invocation slot,
    /// which it lets go just before the turn's receipt settles, so a host that
    /// asks as a receipt settles is not told "idle" while the next turn is
    /// being started. Admission takes the scheduler lock this is read under,
    /// so nothing admitted before the answer is missed by it.
    pub async fn is_idle(&self) -> bool {
        let scheduler = self.inner.scheduler.lock().await;
        scheduler.has_no_work() && self.inner.invocation.try_lock().is_ok()
    }

    /// Continue `turn` with a successor turn, resumed by the host's verified
    /// `actor`.
    ///
    /// A turn with no ending is first given the one its saved facts call for:
    /// its captured stop, its failure, or [`SchedulingCause::Interrupted`]. The successor is then queued as an
    /// ordinary turn under the original caller and initiation: a notice that
    /// the turn was cut off, and the original request, so the model checks
    /// what is already done and carries on or says it is finished. Its
    /// identity is derived from `turn` ([`Resumption`]), so resuming the same
    /// turn again answers [`Resumed::NotOwed`] and queues nothing more
    /// (`resume_twice_queues_one_successor`). A turn whose chain of resumes is
    /// spent is recorded cancelled with [`SchedulingCause::NotResumed`] and left
    /// ended ([`Resumed::Exhausted`]). Either way one
    /// [`ExecutionAuditRecord::TurnResumed`] records it.
    ///
    /// The host decides who may resume a turn before calling this; the SDK
    /// does not re-check a share grant.
    ///
    /// # Errors
    /// What saving the cancellation edge returns, and what
    /// [`Self::enqueue`] returns for the successor. An unrelated saved input
    /// occupying the derived successor ID returns [`AgentError::SubmissionConflict`]
    /// before the source is changed; [`Self::decline_turn`] remains available.
    pub async fn resume_turn(
        &self,
        turn: &OwedTurn,
        actor: ActionContext,
    ) -> Result<Resumed, AgentError> {
        self.resume_turn_at(turn, actor, None).await
    }

    /// [`Self::resume_turn`], with the successor admitted only where it runs
    /// at `mode` ([`Submitter::with_approval_mode`]). Refused with
    /// [`AgentError::ApprovalModeChanged`] where it would run at another, and
    /// then nothing is recorded, or only the turn's stop: either way it is
    /// still owed.
    ///
    /// # Errors
    /// As [`Self::resume_turn`], and [`AgentError::ApprovalModeChanged`].
    pub async fn resume_turn_at(
        &self,
        turn: &OwedTurn,
        actor: ActionContext,
        mode: Option<ApprovalMode>,
    ) -> Result<Resumed, AgentError> {
        let submitter_mode = |submitter: Submitter| match mode {
            Some(mode) => submitter.with_approval_mode(mode),
            None => submitter,
        };
        // Asked first, so a successor that would be refused does not record
        // the turn's stop for nothing.
        if mode.is_some() && mode != self.approval_mode() {
            return Err(AgentError::ApprovalModeChanged);
        }
        let successor = Resumption::of(&turn.execution_id).successor();
        // A spent chain is ended by this decision, so it is no longer owed.
        let end = successor.is_none().then(|| actor.clone());
        let Some((
            OwedSettlement {
                record,
                cause,
                saved,
            },
            scheduler,
        )) = self.settle_owed(turn, OwedDecision::Resume(end)).await?
        else {
            return Ok(Resumed::NotOwed);
        };
        drop(scheduler);
        saved.map_err(AgentError::Storage)?;
        if completes_without_successor(cause) {
            return Ok(Resumed::NotOwed);
        }
        // Settlement released the scheduler. A decline already in flight has
        // to persist NotResumed before this admission, or the same-task
        // re-lock barges ahead of it and queues a successor. Joining that
        // attempt is the decision.
        self.finish_in_flight_decline(&turn.execution_id).await;
        let audit = |resumption| {
            ExecutionAuditRecord::TurnResumed(TurnResumptionRecord::new(
                self.inner.manager.id().clone(),
                turn.execution_id.clone(),
                cause,
                turn.dispatched,
                record.actor.clone(),
                actor.clone(),
                resumption,
            ))
        };
        let Some(successor) = successor else {
            self.record_resumption_audit(audit(TurnResumption::Exhausted))
                .await?;
            return Ok(Resumed::Exhausted);
        };
        let request = successor_request(&record, cause, successor.clone())?;
        let Some(admission) = self
            .accept_work(
                request,
                submitter_mode(
                    Submitter::new(record.actor.clone(), record.initiation.clone())
                        .with_host_facts(record.host_facts.clone()),
                ),
                InvocationKind::Queued,
                NoteCandidates::default(),
                Some(turn.execution_id.clone()),
            )
            .await?
        else {
            return Ok(Resumed::NotOwed);
        };
        Ok(
            match self
                .record_resumption_audit(audit(TurnResumption::Continued { successor }))
                .await
            {
                Ok(()) => Resumed::Continued(admission),
                Err(error) => Resumed::ContinuedUnaudited { admission, error },
            },
        )
    }

    /// Leave `turn` ended instead of resuming it, decided by the host's
    /// verified `actor`: a share grant's turn whose grant no longer admits
    /// it. The turn is recorded cancelled with [`SchedulingCause::NotResumed`]
    /// after its owed stop, a cut-off turn's stop being recorded first, so
    /// it is no longer owed and the decision is made once. One
    /// [`TurnResumption::Declined`] record says so.
    ///
    /// # Errors
    /// What saving the cancellation edges or the audit record returns. Once
    /// NotResumed is applied locally, its audit is attempted even if saving
    /// that decision fails; independent failures are retained together.
    pub async fn decline_turn(
        &self,
        turn: &OwedTurn,
        actor: ActionContext,
    ) -> Result<(), AgentError> {
        let agent = self.clone();
        let turn = turn.clone();
        contain_caller_wake(
            CallerWaiter::Decline(self.inner.manager.id().clone()),
            tokio::spawn(async move { agent.decline_owned(&turn, actor).await }),
        )
        .await
        .map_err(|_| AgentError::Closed)?
    }

    async fn decline_owned(&self, turn: &OwedTurn, actor: ActionContext) -> Result<(), AgentError> {
        let mut joined = {
            let mut attempts = self
                .inner
                .decline_attempts
                .0
                .lock()
                .expect("decline attempts");
            if let Some(joined) = attempts.get(&turn.execution_id) {
                joined.clone()
            } else {
                let (completion, joined) = watch::channel(None);
                attempts.insert(turn.execution_id.clone(), joined.clone());
                let flight = DeclineFlight {
                    attempts: self.inner.decline_attempts.0.clone(),
                    execution: turn.execution_id.clone(),
                };
                let agent = self.clone();
                let turn = turn.clone();
                tokio::spawn(async move {
                    let _flight = flight;
                    completion.send_replace(Some(agent.deliver_decline(&turn, actor).await));
                });
                joined
            }
        };
        loop {
            if let Some(result) = joined.borrow().clone() {
                return result;
            }
            joined.changed().await.map_err(|_| AgentError::Closed)?;
        }
    }

    /// Wait until a decline of `id` that has already started records its
    /// decision. The scheduler must be free: that attempt needs it.
    async fn finish_in_flight_decline(&self, id: &ExecutionId) {
        loop {
            let mut waiting = {
                let attempts = self
                    .inner
                    .decline_attempts
                    .0
                    .lock()
                    .expect("decline attempts");
                let Some(waiting) = attempts.get(id) else {
                    return;
                };
                if waiting.borrow().is_some() {
                    return;
                }
                waiting.clone()
            };
            if waiting.changed().await.is_err() {
                return;
            }
            if waiting.borrow().is_some() {
                return;
            }
        }
    }

    async fn deliver_decline(
        &self,
        turn: &OwedTurn,
        actor: ActionContext,
    ) -> Result<(), AgentError> {
        let existing = self
            .inner
            .manager
            .read_invocations(|history| {
                history
                    .get(turn.index)
                    .filter(|record| record.request.execution_id == turn.execution_id)
                    .and_then(|record| record.decline.clone())
            })
            .await;
        let (event, scheduler) = match existing {
            Some(decision) => (decision.event().clone(), self.inner.scheduler.lock().await),
            None => {
                let Some((settlement, scheduler)) =
                    self.settle_owed(turn, OwedDecision::PrepareDecline).await?
                else {
                    return Ok(());
                };
                let edge = settlement.record.scheduling.last().cloned();
                // settle_owed may have just recorded Interrupted. Read that
                // edge while this attempt still holds the scheduler.
                let edge = self
                    .inner
                    .manager
                    .read_invocations(|history| history.get(turn.index)?.scheduling.last().cloned())
                    .await
                    .or(edge)
                    .ok_or(AgentError::SubmissionConflict)?;
                if completes_without_successor(edge.cause) {
                    return Ok(());
                }
                (not_resumed(&edge, actor)?, scheduler)
            }
        };
        let still_owned = self
            .inner
            .manager
            .read_invocations(|history| {
                let record = &history[turn.index];
                record.decline.is_some()
                    || OwedHistory::new(history, |id| {
                        scheduler.has_receipt(id)
                            || self.inner.lifecycle.active().as_ref() == Some(id)
                    })
                    .at(turn.index)
                    .is_some()
            })
            .await;
        if !still_owned {
            return Ok(());
        }
        let decision = self
            .inner
            .manager
            .prepare_decline(turn.index, event)
            .await
            .map_err(AgentError::Storage)?;
        if decision.acknowledged() {
            return Ok(());
        }
        // The NotResumed edge is part of the same scheduler hold as the
        // preparation. Releasing between them lets resume admit a successor
        // after this decline has already won.
        let saved = self
            .inner
            .manager
            .apply_decline(turn.index)
            .await
            .map_err(AgentError::Storage)?
            .saved;
        drop(scheduler);
        let (cause, reached, submitted) = self
            .inner
            .manager
            .read_invocations(|history| {
                let record = history
                    .get(turn.index)
                    .ok_or(AgentError::SubmissionConflict)?;
                let previous = record
                    .scheduling
                    .get(record.scheduling.len().saturating_sub(2))
                    .ok_or(AgentError::SubmissionConflict)?;
                Ok::<_, AgentError>((previous.cause, dispatched(record), record.actor.clone()))
            })
            .await?;
        let audited = self
            .record_resumption_audit(ExecutionAuditRecord::TurnResumed(
                TurnResumptionRecord::new(
                    self.inner.manager.id().clone(),
                    turn.execution_id.clone(),
                    cause,
                    reached,
                    submitted,
                    decision
                        .event()
                        .actor
                        .clone()
                        .ok_or(AgentError::SubmissionConflict)?,
                    TurnResumption::Declined,
                ),
            ))
            .await;
        let acknowledged = match audited {
            Ok(()) => self
                .inner
                .manager
                .acknowledge_decline(turn.index, saved.is_ok())
                .await
                .map_err(AgentError::Storage),
            Err(error) => Err(error),
        };
        decision_evidence(saved, acknowledged)
    }

    /// Join historical decline receipts whose audit acknowledgement is pending.
    /// This does not resume work or choose another caller. Original preparations
    /// survive empty owed lists and are retried through the same writer and audit.
    ///
    /// # Errors
    /// Retains independent audit and storage failures; every record gets an attempt.
    pub async fn retry_declined_turns(&self) -> Result<(), AgentError> {
        let turns = self
            .inner
            .manager
            .read_invocations(|history| {
                history
                    .iter()
                    .enumerate()
                    .filter_map(|(index, record)| {
                        record
                            .decline
                            .as_ref()
                            .filter(|decision| !decision.acknowledged())
                            .map(|decision| {
                                (
                                    OwedTurn {
                                        index,
                                        execution_id: record.request.execution_id.clone(),
                                        submitted_by: record.actor.clone(),
                                        initiation: record.initiation.clone(),
                                        dispatched: dispatched(record),
                                    },
                                    decision
                                        .event()
                                        .actor
                                        .clone()
                                        .expect("validated decline actor"),
                                )
                            })
                    })
                    .collect::<Vec<_>>()
            })
            .await;
        let mut failure = None;
        for (turn, actor) in turns {
            if let Err(error) = self.decline_turn(&turn, actor).await {
                failure = Some(match failure {
                    None => error,
                    Some(first) => AgentError::MultipleOperationFailures {
                        first_error: Box::new(first),
                        subsequent_error: Box::new(error),
                    }
                    .bounded(),
                });
            }
        }
        if let Err(error) = self.inner.manager.flush_decline_receipts().await {
            let error = AgentError::Storage(error);
            failure = Some(match failure {
                None => error,
                Some(first) => first.with_independent_failure(error),
            });
        }
        failure.map_or(Ok(()), Err)
    }

    /// Find `turn` if it is still owed and record its owed stop if it was
    /// cut off; with `end`, also record that `end` decided not to resume it.
    /// All under the scheduler lock, so two callers never both decide one
    /// turn. Answers the turn's record and why its work was owed.
    async fn settle_owed(
        &self,
        turn: &OwedTurn,
        decision: OwedDecision,
    ) -> Result<Option<(OwedSettlement, MutexGuard<'_, Scheduler>)>, AgentError> {
        let (end, resuming) = match decision {
            OwedDecision::Resume(end) => (end, true),
            OwedDecision::PrepareDecline => (None, false),
        };
        let scheduler = self.inner.scheduler.lock().await;
        let active = self.inner.lifecycle.active();
        let live = |id: &ExecutionId| scheduler.has_receipt(id) || active.as_ref() == Some(id);
        let found = self
            .inner
            .manager
            .read_invocations(|history| {
                let read = OwedHistory::new(history, live);
                let found = history
                    .get(turn.index)
                    .filter(|record| record.request.execution_id == turn.execution_id)
                    .and_then(|record| read.at(turn.index).map(|stop| (record.clone(), stop)));
                if found.is_some()
                    && resuming
                    && end.is_none()
                    && Resumption::of(&turn.execution_id)
                        .successor()
                        .is_some_and(|next| {
                            history
                                .iter()
                                .any(|record| record.request.execution_id == next)
                        })
                {
                    // A canonical successor made this turn NotOwed above. An
                    // occupied noncanonical ID cannot be adopted by first
                    // recording an owed stop. Decline remains available.
                    return Err(AgentError::SubmissionConflict);
                }
                Ok(found)
            })
            .await?;
        let Some((record, stop)) = found else {
            return Ok(None);
        };
        let owed_edge = match stop {
            Stop::Recorded(edge) => edge,
            Stop::CutOff { edge } => {
                self.inner
                    .manager
                    .record_scheduling(turn.index, edge.clone())
                    .await
                    .map_err(AgentError::Storage)?;
                edge
            }
        };
        let saved = if let Some(actor) = end {
            self.inner
                .manager
                .record_scheduling_commit(turn.index, not_resumed(&owed_edge, actor)?)
                .await
                .map_err(AgentError::Storage)?
                .saved
        } else {
            Ok(())
        };
        Ok(Some((
            OwedSettlement {
                record,
                cause: owed_edge.cause,
                saved,
            },
            scheduler,
        )))
    }
}
