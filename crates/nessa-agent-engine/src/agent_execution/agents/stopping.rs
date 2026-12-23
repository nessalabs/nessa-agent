//! Stops one turn, wherever it is, and no other.
//!
//! ```text
//! stop_turn ──▶ lifecycle ──no such turn──▶ queue ──gone──▶ lifecycle ──▶ StopFailure::Ended
//!                 │                          │ waits
//!                 ▼                          ▼
//!       never given, or asked to stop     removed
//! ```
//! A turn is taken from the queue and becomes known to the lifecycle by its id under
//! one scheduler lock. So the lifecycle, asked again after the queue, cannot miss it.
//! It is asked first too, because the queue answers only once the saves before it are
//! done. The model is `docs/state/tla/services/sdk/TurnStop.tla`.

use super::{agent::Agent, lifecycle::TurnStop, scheduling::QueueRemoval, AgentError};
use crate::agent_execution::{
    caller_wake::{contain_caller_wake, CallerWaiter},
    permissions::ActionContext,
    providers::ProviderSessionState,
};
use nessa_agent_domain::agent_execution::executions::ExecutionId;

/// Why [`Agent::stop_turn`] did not stop a turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum StopFailure {
    /// It has ended, is just ending, or is not known here.
    Ended,
    /// It ends with the agent, for a reason that was there first.
    Closing,
    /// The agent has it and cannot stop one turn.
    Unsupported,
    /// It was taken out of the queue, and this went wrong with its record.
    Removed(AgentError),
    /// The agent has it, and this went wrong with asking.
    Asked(AgentError),
}

impl Agent {
    /// Stop the turn `id`. It is taken out of the queue, not given to the agent, or
    /// the agent is asked to stop it. Other turns go on. It answers before the turn
    /// has ended, and goes on when its caller stops waiting. Linear in the turns that
    /// wait or run.
    pub(crate) async fn stop_turn(
        &self,
        id: ExecutionId,
        actor: ActionContext,
    ) -> Result<(), StopFailure> {
        let agent = self.clone();
        let waiter = CallerWaiter::TurnCancel(id.clone());
        let stop = self.session_manager().start(async move {
            if let Some(answer) = agent.stop_selected(&id, &actor).await {
                return answer;
            }
            match agent.remove_queued(id.clone(), actor.clone()).await {
                Ok(QueueRemoval::Removed) => return Ok(()),
                Ok(QueueRemoval::NotPending) => {}
                Err(error) => return Err(StopFailure::Removed(error)),
            }
            let answer = agent.stop_selected(&id, &actor).await;
            answer.unwrap_or(Err(StopFailure::Ended))
        });
        contain_caller_wake(waiter, stop)
            .await
            .unwrap_or(Err(StopFailure::Asked(AgentError::SubmissionUnresolved)))
    }

    /// `None` when the lifecycle knows no such turn.
    async fn stop_selected(
        &self,
        id: &ExecutionId,
        actor: &ActionContext,
    ) -> Option<Result<(), StopFailure>> {
        Some(match self.inner.lifecycle.stop_turn(id, Some(actor)) {
            TurnStop::Absent => return None,
            TurnStop::Stopped => Ok(()),
            TurnStop::Closing => Err(StopFailure::Closing),
            TurnStop::Unsupported => Err(StopFailure::Unsupported),
            TurnStop::Ask {
                session,
                permit,
                turn,
            } => {
                let asked = self.ask_to_stop(&session, &permit, id.clone()).await;
                let refused = asked.as_ref().is_err_and(|failure| {
                    matches!(failure.session_state(), ProviderSessionState::Usable)
                });
                let lifecycle = &self.inner.lifecycle;
                lifecycle.turn_stop_answered(turn, &permit, refused);
                asked.map_err(|failure| StopFailure::Asked(failure.into_parts().0))
            }
        })
    }
}
