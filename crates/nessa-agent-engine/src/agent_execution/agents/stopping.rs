//! Stops one message, wherever it is, and no other.
//!
//! ```text
//! stop_turn ─▶ lifecycle ─no such run─▶ find ─waits─▶ out of the queue ─▶ Withdrawn
//!                 │                       ├─owed──▶ declined ─────────▶ Withdrawn
//!                 ▼                       ├─over──▶ StopFailure::Ended
//!       never given, or the agent         └─runs, settles ─▶ look again
//!       asked; that saved ─▶ Cut
//! ```
//! A run is taken from the queue and becomes known to the lifecycle under one scheduler
//! lock. The lifecycle is asked first, because it answers also while a save holds that
//! lock. The models are `docs/state/tla/services/sdk/TurnStop.tla` for one run and
//! `TurnGoesOn.tla` for a message.

use super::{
    agent::Agent,
    lifecycle::{turn_stopped, TurnStop},
    message::{Found, Place},
    resumption::Declined,
    scheduling::QueueRemoval,
    AgentError, Stopped,
};
use crate::agent_execution::{
    caller_wake::{contain_caller_wake, CallerWaiter},
    permissions::ActionContext,
    providers::ProviderSessionState,
    sessions::InvocationCancellationEvent,
};
use nessa_agent_domain::agent_execution::executions::ExecutionId;

/// What a stop did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoppedTurn {
    /// It waited, or the session owed it a turn. The agent does not get it any more.
    Withdrawn,
    /// Its turn had come, and was cut. It can still end by itself first.
    Cut,
}

/// Why [`Agent::stop_turn`] did not stop a turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum StopFailure {
    /// It is over for good, or is not known here.
    Ended,
    /// The agent is closing, or its run ends for a reason that was there first.
    Closing,
    /// The agent has it and cannot stop one turn.
    Unsupported,
    /// It is stopped here, and this went wrong with its record.
    Unsaved(AgentError),
    /// The agent has it, and this went wrong with asking.
    Asked(AgentError),
}

enum Looked {
    Done(Result<StoppedTurn, StopFailure>),
    /// Something moved it: look again, for this id.
    Again(ExecutionId),
}

impl Agent {
    /// Stop the message `id`, in whichever run it is. Its run is taken out of the
    /// queue, not given to the agent, or the agent is asked to stop it. When no run of
    /// it is here and the session owes it one, it is declined. Other messages go on.
    ///
    /// It answers once that is saved, which can be before the run has ended, and goes on
    /// when its caller stops waiting. Linear in the history.
    pub(crate) async fn stop_turn(
        &self,
        id: ExecutionId,
        actor: ActionContext,
    ) -> Result<StoppedTurn, StopFailure> {
        let agent = self.clone();
        let waiter = CallerWaiter::TurnCancel(id.clone());
        let stop = self.session_manager().start(async move {
            let mut id = id;
            loop {
                match agent.stop_once(&id, &actor).await {
                    Looked::Done(answer) => return answer,
                    Looked::Again(next) => id = next,
                }
                tokio::task::yield_now().await;
            }
        });
        contain_caller_wake(waiter, stop)
            .await
            .unwrap_or(Err(StopFailure::Asked(AgentError::SubmissionUnresolved)))
    }

    async fn stop_once(&self, id: &ExecutionId, actor: &ActionContext) -> Looked {
        match self.stop_selected(id, actor).await {
            Ok(None) => {}
            Ok(Some((run, stop))) => return self.keep_stop(&run, stop).await,
            Err(failure) => return Looked::Done(Err(failure)),
        }
        let scheduler = self.inner.scheduler.lock().await;
        let Some(Found { run, place, .. }) = self.find(&scheduler, id).await else {
            return Looked::Done(Err(StopFailure::Ended));
        };
        let closed = self.stopped() == Some(Stopped::ByCaller);
        match place {
            Place::Waits => match self.withdraw(scheduler, run, actor.clone()).await {
                Ok(QueueRemoval::Removed) => Looked::Done(Ok(StoppedTurn::Withdrawn)),
                Ok(QueueRemoval::NotPending) => Looked::Again(id.clone()),
                Err(error) => Looked::Done(Err(StopFailure::Unsaved(error))),
            },
            Place::Runs => Looked::Again(run),
            Place::Settles(_) if closed => Looked::Done(Err(StopFailure::Closing)),
            Place::Settles(mut settlement) => {
                drop(scheduler);
                let _ = settlement.wait_for(Option::is_some).await;
                Looked::Again(id.clone())
            }
            Place::Owed(..) if closed => Looked::Done(Err(StopFailure::Closing)),
            Place::Owed(turn, _) => {
                drop(scheduler);
                match self.decline_turn(&turn, actor.clone()).await {
                    Ok(Declined::LeftUndone) => Looked::Done(Ok(StoppedTurn::Withdrawn)),
                    Ok(Declined::AlreadyFinished | Declined::GoesOn) => Looked::Again(id.clone()),
                    Err(error) => Looked::Done(Err(StopFailure::Unsaved(error))),
                }
            }
            Place::Over => match self.inner.manager.flush_observed().await {
                Ok(()) => Looked::Done(Err(StopFailure::Ended)),
                Err(_) => Looked::Done(Err(StopFailure::Closing)),
            },
        }
    }

    /// Save that `run` ends by `stop`, so that it is not owed when this process dies
    /// first. Its ending can have been saved meanwhile, and then that one counts.
    async fn keep_stop(&self, run: &ExecutionId, stop: InvocationCancellationEvent) -> Looked {
        match self.inner.manager.record_stop_asked(run, stop).await {
            Ok(true) => Looked::Done(Ok(StoppedTurn::Cut)),
            Ok(false) => Looked::Again(run.clone()),
            Err(error) => Looked::Done(Err(StopFailure::Unsaved(AgentError::Storage(error)))),
        }
    }

    /// `None` when the lifecycle knows no such turn.
    async fn stop_selected(
        &self,
        id: &ExecutionId,
        actor: &ActionContext,
    ) -> Result<Option<(ExecutionId, InvocationCancellationEvent)>, StopFailure> {
        let lifecycle = &self.inner.lifecycle;
        match lifecycle.stop_turn(id, Some(actor)) {
            TurnStop::Absent => Ok(None),
            TurnStop::Stopped { run, stop } => Ok(Some((run, stop))),
            TurnStop::Closing => Err(StopFailure::Closing),
            TurnStop::Unsupported => Err(StopFailure::Unsupported),
            TurnStop::Ask {
                run,
                session,
                permit,
                turn,
            } => {
                let asked = self.ask_to_stop(&session, &permit, run.clone()).await;
                let refused = asked.as_ref().is_err_and(|failure| {
                    matches!(failure.session_state(), ProviderSessionState::Usable)
                });
                let first = lifecycle.turn_stop_answered(turn, &permit, refused);
                if refused && !lifecycle.runs(&run) {
                    return Ok(None);
                }
                asked.map_err(|failure| StopFailure::Asked(failure.into_parts().0))?;
                let own = turn_stopped(Some(actor.clone()));
                Ok(Some((run, first.unwrap_or(own))))
            }
        }
    }
}
