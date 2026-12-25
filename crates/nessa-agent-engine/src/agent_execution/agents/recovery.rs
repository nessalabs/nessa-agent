//! What a message is owed after its run was cut, by the id it was sent under.
//!
//! ```text
//! resume ─▶ find ─owed a run─▶ resume_in ─▶ the next run, or Exhausted
//!            ├─owed, but something later holds it back ─▶ HeldBack
//!            └─else ─▶ NotOwed
//! ```
//! Looking and resuming are one hold of the scheduler lock, on a task of the agent. So of
//! two calls one resumes, and a caller that stops waiting leaves nothing half done. The
//! model is `docs/state/tla/services/sdk/TurnGoesOn.tla`.

use super::{
    message::{Found, Place},
    resumption::{Declined, OwedTurn, Resumed},
    saved_resumption, saved_turns,
    submissions::Settlement,
    AdmissionEvidence, Agent, AgentError, TurnFeed,
};
use crate::agent_execution::{
    caller_wake::{contain_caller_wake, CallerWaiter},
    permissions::ActionContext,
    providers::ApprovalMode,
    sessions::SessionSnapshot,
};
use nessa_agent_core::fate::Owing;
use nessa_agent_domain::agent_execution::executions::{ExecutionId, Resumption};
use std::sync::Arc;
use tokio::sync::watch;

/// A message whose work is owed, and that nothing holds back.
pub(crate) struct OwedMessage {
    /// The id it was sent under.
    pub message: ExecutionId,
    pub turn: OwedTurn,
    /// Whether the agent program was given any run of it.
    pub ran: bool,
}

/// The run that goes on with a message.
pub(crate) struct NextRun {
    pub message: ExecutionId,
    pub run: ExecutionId,
    pub feed: Arc<TurnFeed>,
    pub result: watch::Receiver<Settlement>,
    /// What went wrong with a record of it. It runs all the same.
    pub unrecorded: Option<AgentError>,
}

/// Why a message was not resumed or declined.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RecoveryFailure {
    /// It waits, runs, is over, or is not known here.
    NotOwed,
    /// A later message or a usage limit holds it back.
    HeldBack,
    /// It was cut too often, and is ended now.
    Exhausted,
    Failed(AgentError),
}

impl Agent {
    /// Every message that [`Self::resume_message`] can go on with, in the order they were
    /// sent. Linear in the history.
    pub(crate) async fn owed_messages(&self) -> Vec<OwedMessage> {
        let scheduler = self.inner.scheduler.lock().await;
        let active = self.inner.lifecycle.active();
        let live = |id: &ExecutionId| scheduler.holds(id) || active.as_ref() == Some(id);
        self.inner
            .manager
            .read_observed(|snapshot| {
                let Some(snapshot) = snapshot else {
                    return Vec::new();
                };
                let history = &snapshot.invocations;
                let mut owed: Vec<_> = saved_turns::owed(snapshot, live)
                    .into_iter()
                    .filter(|owed| matches!(owed.owing, Owing::Resume { .. }))
                    .map(|owed| {
                        let record = &history[owed.index];
                        let run = &record.request.execution_id;
                        let message = saved_resumption::message_id(history, run).clone();
                        let known = saved_turns::message_record(snapshot, run);
                        OwedMessage {
                            turn: OwedTurn::of(owed.index, record),
                            ran: known.is_none_or(|known| known.ran),
                            message,
                        }
                    })
                    .collect();
                owed.sort_by_key(|owed| {
                    history
                        .iter()
                        .position(|record| record.request.execution_id == owed.message)
                });
                owed
            })
            .await
    }

    /// Go on with the message `id` in a new run, at `mode` when one is named.
    pub(crate) async fn resume_message(
        &self,
        id: ExecutionId,
        actor: ActionContext,
        mode: Option<ApprovalMode>,
    ) -> Result<NextRun, RecoveryFailure> {
        let agent = self.clone();
        let waiter = CallerWaiter::Admission(id.clone());
        let resumed = self
            .inner
            .manager
            .start(async move { agent.resume_found(&id, actor, mode).await });
        contain_caller_wake(waiter, resumed)
            .await
            .unwrap_or(Err(RecoveryFailure::Failed(
                AgentError::SubmissionUnresolved,
            )))
    }

    async fn resume_found(
        &self,
        id: &ExecutionId,
        actor: ActionContext,
        mode: Option<ApprovalMode>,
    ) -> Result<NextRun, RecoveryFailure> {
        let scheduler = self.inner.scheduler.lock().await;
        let found = self.find(&scheduler, id).await;
        let Some(Found {
            message,
            run,
            place: Place::Owed(turn, Owing::Resume { .. }),
        }) = found
        else {
            return Err(RecoveryFailure::NotOwed);
        };
        let active = self.inner.lifecycle.active();
        let live = |id: &ExecutionId| scheduler.holds(id) || active.as_ref() == Some(id);
        let goes_on = |history: &SessionSnapshot| {
            saved_turns::owed(history, live).iter().any(|owed| {
                history.invocations[owed.index].request.execution_id == run
                    && matches!(owed.owing, Owing::Resume { .. })
            })
        };
        let goes_on = self
            .inner
            .manager
            .read_observed(|snapshot| snapshot.is_some_and(goes_on))
            .await;
        if !goes_on {
            return Err(RecoveryFailure::HeldBack);
        }
        if self.stopped().is_some() {
            return Err(RecoveryFailure::Failed(AgentError::Closed));
        }
        let next = Resumption::of(&run).successor().map(|next| {
            let feed = self.follow(next.clone());
            feed.began_late();
            (next, feed)
        });
        let resumed = self.resume_in(scheduler, &turn, actor, mode).await;
        let (admission, unaudited) = match resumed.map_err(RecoveryFailure::Failed)? {
            Resumed::Continued(admission) => (admission, None),
            Resumed::ContinuedUnaudited { admission, error } => (admission, Some(error)),
            Resumed::Exhausted => return Err(RecoveryFailure::Exhausted),
            Resumed::NotOwed => return Err(RecoveryFailure::NotOwed),
        };
        let (_, result, evidence) = admission.into_parts();
        let unsaved = match evidence {
            AdmissionEvidence::Acknowledged => None,
            AdmissionEvidence::Failed(failure) => match failure.storage() {
                Some(error) if failure.audit().is_none() => {
                    Some(AgentError::Storage(error.clone()))
                }
                _ => Some(AgentError::AuditFailure),
            },
        };
        let (run, feed) = next.expect("a message that goes on has a next run");
        Ok(NextRun {
            message,
            run,
            feed,
            result,
            unrecorded: unsaved.or(unaudited.map(|_| AgentError::AuditFailure)),
        })
    }

    /// End the message `id` without the work it is owed. One that was declined before is
    /// declined still, and what is missing of that record is written.
    pub(crate) async fn decline_message(
        &self,
        id: &ExecutionId,
        actor: ActionContext,
    ) -> Result<(), RecoveryFailure> {
        let scheduler = self.inner.scheduler.lock().await;
        let found = self.find(&scheduler, id).await;
        let turn = match found {
            Some(Found {
                place: Place::Owed(turn, _),
                ..
            }) => Some(turn),
            Some(Found {
                run,
                place: Place::Over,
                ..
            }) => self.declined(&run).await,
            _ => None,
        };
        drop(scheduler);
        let turn = turn.ok_or(RecoveryFailure::NotOwed)?;
        match self.decline_turn(&turn, actor).await {
            Ok(Declined::LeftUndone) => Ok(()),
            Ok(Declined::AlreadyFinished | Declined::GoesOn) => Err(RecoveryFailure::NotOwed),
            Err(error) => Err(RecoveryFailure::Failed(error)),
        }
    }

    async fn declined(&self, run: &ExecutionId) -> Option<OwedTurn> {
        self.inner
            .manager
            .read_invocations(|history| {
                let mut records = history.iter().enumerate();
                let found = records.find(|(_, record)| &record.request.execution_id == run);
                let (index, record) = found.filter(|(_, record)| record.decline.is_some())?;
                Some(OwedTurn::of(index, record))
            })
            .await
    }

    /// Write down every ending that is known and not saved: of runs that had ended, and of
    /// earlier declines and withdrawals. Each gets its attempt, and the failures come back
    /// as one.
    pub(crate) async fn settle_known(&self) -> Result<(), AgentError> {
        let agent = self.clone();
        let waiter = CallerWaiter::Decline(self.inner.manager.id().clone());
        let settled = self.inner.manager.start(async move {
            let finished = agent.settle_finished_turns().await.map(drop);
            let declined = agent.retry_declined_turns().await;
            let withdrawn = agent.retry_cancelled_receipts().await;
            let failures = [finished, declined, withdrawn];
            let failures = failures.into_iter().filter_map(Result::err);
            failures
                .reduce(|first, next| {
                    AgentError::MultipleOperationFailures {
                        first_error: Box::new(first),
                        subsequent_error: Box::new(next),
                    }
                    .bounded()
                })
                .map_or(Ok(()), Err)
        });
        contain_caller_wake(waiter, settled)
            .await
            .unwrap_or(Err(AgentError::SubmissionUnresolved))
    }
}
