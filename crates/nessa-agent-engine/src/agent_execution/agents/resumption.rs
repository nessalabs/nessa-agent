//! Continues turns that a restart, the host's own shutdown, or a failure a
//! retry can fix cut off.
//!
//! ```text
//! host opens the Agent again -> owed_turns -> OwedTurn per cut-off turn
//! host checks who may resume it -> resume_turn
//!     |-> cut off (no result, nothing running it): record Cancelled(Interrupted)
//!     |-> derived successor id (Resumption) -> accept_work as an ordinary queued turn
//!     '-> TurnResumed audit: Continued { successor } | Exhausted
//! ```
//!
//! The saved history alone decides what is owed, and that rule is not here:
//! [`saved_turns`](super::saved_turns) reads the records as steps and
//! [`nessa_agent_core`] answers. This module does what an owed turn needs. One
//! that only lacks its ending ([`Owing::Ending`], [`Owing::Finish`]) gets it
//! written down and is not continued. Nessa never re-runs a tool: the successor gives the model a notice and the
//! original request, and the model checks what is done and carries on, or
//! says it is finished.
#![deny(missing_docs)]

use super::agent::told_two_endings;
use super::saved_turns::{self, dispatched, ended_owed, stopped_owed};
use super::scheduling::Scheduler;
use super::{Agent, AgentError, QueueAdmission};
use crate::agent_execution::caller_wake::{contain_caller_wake, CallerWaiter};
use crate::agent_execution::{
    executions::{
        ExecutionAuditRecord, ExecutionRequest, ExecutionUpdate, Submitter, TurnResumption,
        TurnResumptionRecord,
    },
    permissions::ActionContext,
    providers::{ApprovalMode, ExecutionReport},
    sessions::{
        InvocationRecord, InvocationSchedulingEvent, NoteCandidates, SessionSnapshot, StorageError,
    },
};
use nessa_agent_core::fate::Owing;
use nessa_agent_domain::agent_execution::{
    executions::{
        ExecutionId, ExecutionOutcome, Initiation, InvocationKind, InvocationStage, Resumption,
        SchedulingCause, SchedulingInitiator, SchedulingTransition, SubmissionMode,
    },
    prompts::{PromptText, UserMessage},
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::{watch, MutexGuard};

type DeclineResult = watch::Receiver<Option<Result<Declined, AgentError>>>;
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
    owing: Owing,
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
    fn of(index: usize, record: &InvocationRecord) -> Self {
        Self {
            index,
            execution_id: record.request.execution_id.clone(),
            submitted_by: record.actor.clone(),
            initiation: record.initiation.clone(),
            dispatched: dispatched(record),
        }
    }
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

/// What [`Agent::decline_turn`] found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Declined {
    /// The turn is ended without its work done, and will not be resumed.
    LeftUndone,
    /// The agent had finished it before anyone declined it.
    AlreadyFinished,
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
    canonical_successor(history, *positions.get(execution)?, &positions)
        .map(|index| history[index].request.execution_id.clone())
}

/// For each turn of `history`, the place of its canonical successor.
pub(super) fn canonical_successors(history: &[InvocationRecord]) -> Vec<Option<usize>> {
    let positions = positions(history);
    (0..history.len())
        .map(|index| canonical_successor(history, index, &positions))
        .collect()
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
fn canonical_successor(
    history: &[InvocationRecord],
    index: usize,
    positions: &HashMap<&ExecutionId, usize>,
) -> Option<usize> {
    let source = &history[index];
    let next = Resumption::of(&source.request.execution_id).successor()?;
    let successor = *positions.get(&next).filter(|&&place| place > index)?;
    let edge = source.scheduling.last()?;
    (ended_owed(source) && matches_resumption_admission(source, &history[successor], edge.cause))
        .then_some(successor)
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
        source.scheduling.iter().enumerate().any(|(at, edge)| {
            stopped_owed(source, at) && matches_resumption_admission(source, successor, edge.cause)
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
/// attempt is therefore still an exact Stop target. A turn that only lacks its
/// ending is here too, since opening the Agent has that to settle.
pub fn owed_turn_ids(snapshot: &SessionSnapshot) -> Vec<ExecutionId> {
    owed_ids(snapshot, |_| true)
}

/// What the saved history says will become of the words of turns that ended.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EndedTurns {
    /// Those of [`owed_turn_ids`] whose words are owed to the agent again. An
    /// exhausted chain is here until the host declines it.
    pub resumable: Vec<ExecutionId>,
    /// Those that will never be sent: the host stopped them before the agent was
    /// given the words, in this turn or an earlier one of its chain, and a newer
    /// message or a usage limit left them behind before anybody decided about
    /// them. Sending one again as a new message repeats nothing.
    pub unsent: Vec<ExecutionId>,
}

/// [`EndedTurns`] of a saved session, in one reading of its history.
pub fn ended_turns(snapshot: &SessionSnapshot) -> EndedTurns {
    let (owed, unsent) = saved_turns::left(snapshot);
    let id = |index: usize| snapshot.invocations[index].request.execution_id.clone();
    EndedTurns {
        resumable: owed
            .into_iter()
            .filter(|owed| matches!(owed.owing, Owing::Resume { .. }))
            .map(|owed| id(owed.index))
            .collect(),
        unsent: unsent.into_iter().map(id).collect(),
    }
}

/// Those of [`owed_turn_ids`] the agent had finished: only their result or
/// ending is still to be saved ([`Agent::settle_finished_turns`]).
pub fn finished_turn_ids(snapshot: &SessionSnapshot) -> Vec<ExecutionId> {
    owed_ids(snapshot, |owing| owing == Owing::Finish)
}

fn owed_ids(snapshot: &SessionSnapshot, wanted: impl Fn(Owing) -> bool) -> Vec<ExecutionId> {
    saved_turns::owed(snapshot, |_| false)
        .into_iter()
        .filter(|owed| wanted(owed.owing))
        .map(|owed| {
            snapshot.invocations[owed.index]
                .request
                .execution_id
                .clone()
        })
        .collect()
}

/// The edge that ends an owed turn: the one it stopped at, or for a turn whose
/// process ended first, a cancellation with the cause and caller of the stop
/// already captured. Answers whether it still has to be recorded.
fn owed_edge(record: &InvocationRecord) -> Result<(InvocationSchedulingEvent, bool), AgentError> {
    let last = record
        .scheduling
        .last()
        .ok_or(AgentError::SubmissionConflict)?;
    if matches!(
        last.stage,
        InvocationStage::Cancelled | InvocationStage::Settled
    ) {
        return Ok((last.clone(), false));
    }
    let stop = saved_turns::captured_stop(record);
    let actor = stop.and_then(|(_, actor)| actor.cloned());
    let transition = SchedulingTransition::new(
        last.kind,
        last.target.clone(),
        Some(last.stage),
        InvocationStage::Cancelled,
        stop.map_or(SchedulingCause::Interrupted, |(cause, _)| cause),
        if actor.is_some() {
            SchedulingInitiator::Caller
        } else {
            SchedulingInitiator::Automatic
        },
    )
    .map_err(|error| AgentError::InvalidInput(error.to_string()))?;
    Ok((saved_edge(&transition, actor), true))
}

fn saved_edge(
    transition: &SchedulingTransition,
    actor: Option<ActionContext>,
) -> InvocationSchedulingEvent {
    InvocationSchedulingEvent {
        kind: transition.kind(),
        target: transition.target().cloned(),
        before: transition.before(),
        stage: transition.stage(),
        cause: transition.cause(),
        actor,
        steering_failure: None,
        at_ms: None,
    }
}

/// The host's decision not to resume a turn whose last edge is `owed`, an
/// owed cancellation or a failure a retry can fix, made by `actor`.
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
    Ok(saved_edge(&transition, Some(actor)))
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
            .read_observed(|snapshot| {
                let Some(snapshot) = snapshot else {
                    return Vec::new();
                };
                saved_turns::owed(snapshot, live)
                    .into_iter()
                    .map(|owed| OwedTurn::of(owed.index, &snapshot.invocations[owed.index]))
                    .collect()
            })
            .await
    }

    /// Write down what is missing of every turn the agent had finished when the
    /// process ended ([`finished_turn_ids`]), and answer how many there were.
    /// Nothing is sent and nothing is decided, so this needs no attached
    /// provider, permission or approval mode, and it comes before any question
    /// about resuming or stopping the turns that are left.
    ///
    /// # Errors
    /// The first turn whose result or ending could not be saved; every other
    /// one still gets its attempt. What was not saved is kept: this process
    /// saves it with the other retained records, and after a restart the turn
    /// is found unfinished again.
    pub async fn settle_finished_turns(&self) -> Result<usize, AgentError> {
        let scheduler = self.inner.scheduler.lock().await;
        let active = self.inner.lifecycle.active();
        let live = |id: &ExecutionId| scheduler.has_receipt(id) || active.as_ref() == Some(id);
        let finished: Vec<_> = self
            .inner
            .manager
            .read_observed(|snapshot| {
                let Some(snapshot) = snapshot else {
                    return Vec::new();
                };
                saved_turns::owed(snapshot, live)
                    .into_iter()
                    .filter(|owed| owed.owing == Owing::Finish)
                    .map(|owed| (owed.index, snapshot.invocations[owed.index].clone()))
                    .collect()
            })
            .await;
        let mut failure = None;
        for (index, record) in &finished {
            if let Err(error) = self.settle_finished(*index, record).await {
                failure.get_or_insert(error);
            }
        }
        failure.map_or(Ok(finished.len()), Err)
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
    /// A turn cut off with no result is first recorded cancelled with
    /// [`SchedulingCause::Interrupted`]. The successor is then queued as an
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
                owing,
                saved,
            },
            scheduler,
        )) = self.settle_owed(turn, OwedDecision::Resume(end)).await?
        else {
            return Ok(Resumed::NotOwed);
        };
        drop(scheduler);
        saved.map_err(AgentError::Storage)?;
        if owing == Owing::Ending {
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
    /// [`TurnResumption::Declined`] record says so. A turn the agent had
    /// finished gets its result and ending instead, and no decision.
    ///
    /// # Errors
    /// What saving the cancellation edges or the audit record returns. Once
    /// NotResumed is applied locally, its audit is attempted even if saving
    /// that decision fails; independent failures are retained together.
    pub async fn decline_turn(
        &self,
        turn: &OwedTurn,
        actor: ActionContext,
    ) -> Result<Declined, AgentError> {
        let agent = self.clone();
        let turn = turn.clone();
        contain_caller_wake(
            CallerWaiter::Decline(self.inner.manager.id().clone()),
            tokio::spawn(async move { agent.decline_owned(&turn, actor).await }),
        )
        .await
        .map_err(|_| AgentError::Closed)?
    }

    async fn decline_owned(
        &self,
        turn: &OwedTurn,
        actor: ActionContext,
    ) -> Result<Declined, AgentError> {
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
    ) -> Result<Declined, AgentError> {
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
                    return Ok(self.ended_as(turn).await);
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
                if settlement.owing == Owing::Ending {
                    return Ok(Declined::LeftUndone);
                }
                (not_resumed(&edge, actor)?, scheduler)
            }
        };
        let still_owned = self
            .inner
            .manager
            .read_observed(|snapshot| {
                let snapshot = snapshot.expect("the declined turn is in it");
                let record = &snapshot.invocations[turn.index];
                let live = |id: &ExecutionId| {
                    scheduler.has_receipt(id) || self.inner.lifecycle.active().as_ref() == Some(id)
                };
                record.decline.is_some()
                    || saved_turns::owed(snapshot, live)
                        .iter()
                        .any(|owed| owed.index == turn.index)
            })
            .await;
        if !still_owned {
            drop(scheduler);
            return Ok(self.ended_as(turn).await);
        }
        let decision = self
            .inner
            .manager
            .prepare_decline(turn.index, event)
            .await
            .map_err(AgentError::Storage)?;
        if decision.acknowledged() {
            return Ok(Declined::LeftUndone);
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
        decision_evidence(saved, acknowledged).map(|()| Declined::LeftUndone)
    }

    /// How a turn that is no longer owed ended.
    async fn ended_as(&self, turn: &OwedTurn) -> Declined {
        let finished = self
            .inner
            .manager
            .read_invocations(|history| {
                history.get(turn.index).is_some_and(|record| {
                    let known = record.agent_outcome().or(record.local_outcome);
                    known.is_some_and(|outcome| outcome != ExecutionOutcome::Cancelled)
                })
            })
            .await;
        if finished {
            Declined::AlreadyFinished
        } else {
            Declined::LeftUndone
        }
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
                                    OwedTurn::of(index, record),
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

    /// Write down what is missing of a finished turn: its result, if the
    /// process ended before that was saved, and its ending. An ending that is
    /// not saved is retained by the manager, which saves it later.
    async fn settle_finished(
        &self,
        index: usize,
        record: &InvocationRecord,
    ) -> Result<(), AgentError> {
        let last = record
            .scheduling
            .last()
            .ok_or(AgentError::SubmissionConflict)?;
        let manager = &self.inner.manager;
        let settled = async {
            if let (None, Some(outcome)) = (&record.result, record.agent_outcome()) {
                let report = record.provider_report.clone();
                let settled = report.map_or(Ok(outcome), ExecutionReport::into_result);
                let reported = record.events.iter().find_map(|event| match event.update() {
                    ExecutionUpdate::Finished(reported) => Some(*reported),
                    _ => None,
                });
                let result = match reported.and_then(|told| told_two_endings(told, &settled)) {
                    Some(error) => Err(AgentError::ExecutionObservation {
                        error: Box::new(error),
                        execution_result: Some(Box::new(settled)),
                    }
                    .bounded()),
                    None => settled,
                };
                manager.finish(index, result).await?;
            }
            let transition = SchedulingTransition::new(
                last.kind,
                last.target.clone(),
                Some(last.stage),
                InvocationStage::Settled,
                manager.scheduling_settlement_cause(index).await?,
                SchedulingInitiator::Automatic,
            )
            .map_err(|error| StorageError::Corrupt(error.to_string()))?;
            manager
                .record_scheduling(index, saved_edge(&transition, None))
                .await
        };
        settled.await.map_err(AgentError::Storage)
    }

    /// Find `turn` if it is still owed and record its owed stop if it was
    /// cut off; with `end`, also record that `end` decided not to resume it,
    /// unless the turn is owed only its ending and there is nothing to decide.
    /// A turn the agent had finished is settled instead, and is not owed.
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
            .read_observed(|snapshot| {
                let Some(snapshot) = snapshot else {
                    return Ok(None);
                };
                let history = &snapshot.invocations;
                let found = history
                    .get(turn.index)
                    .filter(|record| record.request.execution_id == turn.execution_id)
                    .and_then(|record| {
                        saved_turns::owed(snapshot, live)
                            .into_iter()
                            .find(|owed| owed.index == turn.index)
                            .map(|owed| (record.clone(), owed.owing))
                    });
                if matches!(found, Some((_, Owing::Resume { .. })))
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
        let Some((record, owing)) = found else {
            return Ok(None);
        };
        if owing == Owing::Finish {
            self.settle_finished(turn.index, &record).await?;
            return Ok(None);
        }
        let (owed_edge, unrecorded) = owed_edge(&record)?;
        if unrecorded {
            self.inner
                .manager
                .record_scheduling(turn.index, owed_edge.clone())
                .await
                .map_err(AgentError::Storage)?;
        }
        let given_up = end.filter(|_| owing != Owing::Ending);
        let saved = if let Some(actor) = given_up {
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
                owing,
                saved,
            },
            scheduler,
        )))
    }
}
