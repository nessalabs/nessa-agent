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
use super::saved_resumption::successor_request;
use super::saved_turns::{self, dispatched};
use super::scheduling::Scheduler;
use super::{resumed_turn_id, Agent, AgentError, QueueAdmission};
use crate::agent_execution::caller_wake::{contain_caller_wake, CallerWaiter};
use crate::agent_execution::{
    executions::{ExecutionAuditRecord, ExecutionUpdate, Submitter, TurnResumption},
    permissions::ActionContext,
    providers::{ApprovalMode, ExecutionReport},
    sessions::{
        InvocationRecord, InvocationSchedulingEvent, NoteCandidates, SessionSnapshot, StorageError,
    },
};
use nessa_agent_core::fate::{Owing, Stands};
use nessa_agent_domain::agent_execution::executions::{
    ExecutionId, ExecutionOutcome, Initiation, InvocationKind, InvocationStage, Resumption,
    SchedulingCause, SchedulingInitiator, SchedulingTransition,
};
use nessa_agent_ports::runner::turn_resumption;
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
    pub(super) fn of(index: usize, record: &InvocationRecord) -> Self {
        Self {
            index,
            execution_id: record.request.execution_id.clone(),
            submitted_by: record.actor.clone(),
            initiation: record.initiation.clone(),
            dispatched: dispatched(record),
        }
    }
    /// What it is owed by its own message's turns alone. A later message or a usage
    /// limit that holds it back does not end it, so it can still be declined.
    fn stands_owed(
        &self,
        snapshot: &SessionSnapshot,
        live: impl Fn(&ExecutionId) -> bool,
    ) -> Option<Owing> {
        match saved_turns::stands(snapshot, &self.execution_id, live)? {
            (index, Stands::Owed(owing)) if index == self.index => Some(owing),
            _ => None,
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
    /// It was not owed: it runs here, or was resumed first. Nothing was decided.
    GoesOn,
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

/// The ending that follows `last` when nobody asked for it.
fn ended_by_itself(
    last: &InvocationSchedulingEvent,
    stage: InvocationStage,
    cause: SchedulingCause,
) -> Result<InvocationSchedulingEvent, StorageError> {
    let transition = SchedulingTransition::new(
        last.kind,
        last.target.clone(),
        Some(last.stage),
        stage,
        cause,
        SchedulingInitiator::Automatic,
    )
    .map_err(|error| StorageError::Corrupt(error.to_string()))?;
    Ok(saved_edge(&transition, None))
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
        let live = |id: &ExecutionId| scheduler.holds(id) || active.as_ref() == Some(id);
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

    /// Write down what is missing of every turn that had ended, and does not go
    /// on, when the process ended ([`finished_turn_ids`](nessa_agent_ports::agent_execution::agents::saved_resumption::finished_turn_ids)), and answer how many there were.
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
        let live = |id: &ExecutionId| scheduler.holds(id) || active.as_ref() == Some(id);
        let finished: Vec<_> = self
            .inner
            .manager
            .read_observed(|snapshot| {
                let Some(snapshot) = snapshot else {
                    return Vec::new();
                };
                saved_turns::owed(snapshot, live)
                    .into_iter()
                    .filter(|owed| !matches!(owed.owing, Owing::Resume { .. }))
                    .map(|owed| {
                        let record = snapshot.invocations[owed.index].clone();
                        (owed.index, owed.owing, record)
                    })
                    .collect()
            })
            .await;
        let mut failure = None;
        for (index, owing, record) in &finished {
            let written = match owing {
                Owing::Ending => self.write_stop(*index, record).await,
                _ => self.write_ending(*index, record).await.map(drop),
            };
            if let Err(error) = written {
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
        let agent = self.clone();
        let turn = turn.clone();
        let waiter = CallerWaiter::Admission(turn.execution_id.clone());
        contain_caller_wake(
            waiter,
            self.inner.manager.start(async move {
                let scheduler = agent.inner.scheduler.lock().await;
                agent.resume_in(scheduler, &turn, actor, mode).await
            }),
        )
        .await
        .map_err(|_| AgentError::SubmissionUnresolved)?
    }

    /// [`Self::resume_turn_at`] by a caller that holds the scheduler. It is held until
    /// the successor is admitted, so of two callers one resumes the turn, and a decline
    /// comes before all of it or after.
    pub(super) async fn resume_in(
        &self,
        scheduler: MutexGuard<'_, Scheduler>,
        turn: &OwedTurn,
        actor: ActionContext,
        mode: Option<ApprovalMode>,
    ) -> Result<Resumed, AgentError> {
        // Asked first, so a successor that would be refused does not record
        // the turn's stop for nothing.
        if mode.is_some() && mode != self.approval_mode() {
            return Err(AgentError::ApprovalModeChanged);
        }
        let successor = Resumption::of(&turn.execution_id).successor();
        // A spent chain is ended by this decision, so it is no longer owed.
        let end = successor.is_none().then(|| actor.clone());
        let decision = OwedDecision::Resume(end);
        let Some(OwedSettlement {
            record,
            cause,
            owing,
            saved,
        }) = self.settle_owed(&scheduler, turn, decision).await?
        else {
            return Ok(Resumed::NotOwed);
        };
        saved.map_err(AgentError::Storage)?;
        if owing == Owing::Ending {
            return Ok(Resumed::NotOwed);
        }
        let audit = |resumption| {
            ExecutionAuditRecord::TurnResumed(turn_resumption(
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
            drop(scheduler);
            self.record_resumption_audit(audit(TurnResumption::Exhausted))
                .await?;
            return Ok(Resumed::Exhausted);
        };
        let request = successor_request(&record, cause, successor.clone())?;
        let submitter = Submitter::new(record.actor.clone(), record.initiation.clone())
            .with_host_facts(record.host_facts.clone());
        let submitter = match mode {
            Some(mode) => submitter.with_approval_mode(mode),
            None => submitter,
        };
        let admission = self
            .accept_work_in(
                scheduler,
                request,
                submitter,
                InvocationKind::Queued,
                NoteCandidates::default(),
                Some(turn.execution_id.clone()),
            )
            .await?;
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
    /// finished gets its result and ending instead, and no decision. One that was
    /// left unsent for good stays as it is.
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
            self.inner
                .manager
                .start(async move { agent.decline_owned(&turn, actor).await }),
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
                self.inner.manager.start(async move {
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
        let scheduler = self.inner.scheduler.lock().await;
        let left_unsent = |snapshot: &SessionSnapshot| {
            let (_, unsent) = saved_turns::left(snapshot);
            unsent.contains(&turn.index)
        };
        let left_unsent = self
            .inner
            .manager
            .read_observed(|snapshot| snapshot.is_some_and(left_unsent))
            .await;
        if existing.is_none() && left_unsent {
            return Ok(Declined::LeftUndone);
        }
        let event = match existing {
            Some(decision) => decision.event().clone(),
            None => {
                let decision = OwedDecision::PrepareDecline;
                let Some(settlement) = self.settle_owed(&scheduler, turn, decision).await? else {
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
                not_resumed(&edge, actor)?
            }
        };
        let still_owned = self
            .inner
            .manager
            .read_observed(|snapshot| {
                let snapshot = snapshot.expect("the declined turn is in it");
                let record = &snapshot.invocations[turn.index];
                let live = |id: &ExecutionId| {
                    scheduler.holds(id) || self.inner.lifecycle.active().as_ref() == Some(id)
                };
                record.decline.is_some() || turn.stands_owed(snapshot, live).is_some()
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
            .record_resumption_audit(ExecutionAuditRecord::TurnResumed(turn_resumption(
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
            )))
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

    /// What became of a turn that is not owed.
    async fn ended_as(&self, turn: &OwedTurn) -> Declined {
        self.inner
            .manager
            .read_invocations(|history| {
                let Some(record) = history.get(turn.index) else {
                    return Declined::LeftUndone;
                };
                let known = record.agent_outcome().or(record.local_outcome);
                if known.is_some_and(|outcome| outcome != ExecutionOutcome::Cancelled) {
                    Declined::AlreadyFinished
                } else if record.ending().is_none()
                    || resumed_turn_id(history, &turn.execution_id).is_some()
                {
                    Declined::GoesOn
                } else {
                    Declined::LeftUndone
                }
            })
            .await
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

    /// Write down the ending of a turn that was stopped, or that it is too late to send.
    async fn write_stop(&self, index: usize, record: &InvocationRecord) -> Result<(), AgentError> {
        let (ending, _) = owed_edge(record)?;
        let saved = self.inner.manager.record_scheduling(index, ending).await;
        saved.map_err(AgentError::Storage)
    }

    /// Write down what is missing of a turn whose end is known: its result, if the
    /// process ended before that was saved, and its ending, which is the answer.
    /// An ending that is not saved is retained by the manager, which saves it later.
    async fn write_ending(
        &self,
        index: usize,
        record: &InvocationRecord,
    ) -> Result<InvocationSchedulingEvent, AgentError> {
        let last = record
            .scheduling
            .last()
            .ok_or(AgentError::SubmissionConflict)?;
        let manager = &self.inner.manager;
        let settled = async {
            let told = record.agent_outcome();
            let by_policy = record.local_cancellation.is_none() && record.stopped_by_policy();
            let held_back = !dispatched(record)
                && record.result.is_none()
                && record.provider_report.is_none()
                && !by_policy
                && saved_turns::captured_stop(record).is_none();
            if held_back {
                let ending = ended_by_itself(
                    last,
                    InvocationStage::Cancelled,
                    SchedulingCause::RunnerStopped,
                )?;
                manager.record_scheduling(index, ending.clone()).await?;
                return Ok(ending);
            }
            let answered =
                told.is_some() || by_policy || saved_turns::known_failure(record).is_some();
            let answer = record
                .provider_report
                .clone()
                .filter(|_| answered)
                .map(ExecutionReport::into_result)
                .or(told.map(Ok));
            if record.result.is_none() && answer.is_none() {
                let (ending, _) = owed_edge(record).map_err(|error| {
                    StorageError::Corrupt(format!("a refused turn has no ending: {error}"))
                })?;
                manager.record_scheduling(index, ending.clone()).await?;
                return Ok(ending);
            }
            if let (None, Some(settled)) = (&record.result, answer) {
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
            let cause = if dispatched(record) {
                manager.scheduling_settlement_cause(index).await?
            } else {
                SchedulingCause::DispatchFailed
            };
            let ending = ended_by_itself(last, InvocationStage::Settled, cause)?;
            manager.record_scheduling(index, ending.clone()).await?;
            Ok(ending)
        };
        settled.await.map_err(AgentError::Storage)
    }

    /// Find `turn` if it is still owed and record its owed stop if it was
    /// cut off; with `end`, also record that `end` decided not to resume it,
    /// unless the turn is owed only its ending and there is nothing to decide.
    /// A turn that had ended and does not go on is settled instead, and is not owed.
    /// The caller holds `scheduler`, so two never both decide one turn. Answers the
    /// turn's record and why its work was owed.
    async fn settle_owed(
        &self,
        scheduler: &Scheduler,
        turn: &OwedTurn,
        decision: OwedDecision,
    ) -> Result<Option<OwedSettlement>, AgentError> {
        let (end, resuming) = match decision {
            OwedDecision::Resume(end) => (end, true),
            OwedDecision::PrepareDecline => (None, false),
        };
        let active = self.inner.lifecycle.active();
        let live = |id: &ExecutionId| scheduler.holds(id) || active.as_ref() == Some(id);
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
                        let mut owed = saved_turns::owed(snapshot, live).into_iter();
                        let owing = owed.find(|owed| owed.index == turn.index);
                        let owing = match owing.map(|owed| owed.owing) {
                            None if !resuming => turn.stands_owed(snapshot, live)?,
                            owing => owing?,
                        };
                        Some((record.clone(), owing))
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
            self.write_ending(turn.index, &record).await?;
            return Ok(None);
        }
        let (mut owed_edge, unrecorded) = owed_edge(&record)?;
        let failed = owing != Owing::Ending && saved_turns::known_failure(&record).is_some();
        if unrecorded && failed {
            owed_edge = self.write_ending(turn.index, &record).await?;
        } else if unrecorded {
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
        Ok(Some(OwedSettlement {
            record,
            cause: owed_edge.cause,
            owing,
            saved,
        }))
    }
}
