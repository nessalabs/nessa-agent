//! Stops one turn, wherever it is, and no other.
//!
//! ```text
//! stop_turn ──▶ queue ──gone──▶ lifecycle ──given──▶ agent program ──▶ StopFailure::Ended
//!                 │ waits           │ selected            │ has it
//!                 ▼                 ▼                     ▼
//!              removed        marked: never given    asked to stop
//! ```
//! A turn only moves to the right. It is taken from the queue and becomes known to
//! the lifecycle by its id under one scheduler lock, so asking the owners in this
//! order cannot miss it. The model is
//! `docs/state/tla/services/sdk/TurnStop.tla`.

use super::{agent::Agent, scheduling::QueueRemoval, AgentError};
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
            match agent.remove_queued(id.clone(), actor).await {
                Ok(QueueRemoval::Removed) => return Ok(()),
                Ok(QueueRemoval::NotPending) => {}
                Err(error) => return Err(StopFailure::Removed(error)),
            }
            let Err(failure) = agent.cancel_turn(id.clone()).await else {
                return Ok(());
            };
            let usable = matches!(failure.session_state(), ProviderSessionState::Usable);
            match failure.into_parts().0 {
                AgentError::Unsupported(_) if usable => Err(
                    if agent.active_execution_id() == Some(id) && !agent.supports_turn_cancel() {
                        StopFailure::Unsupported
                    } else {
                        StopFailure::Ended
                    },
                ),
                error => Err(StopFailure::Asked(error)),
            }
        });
        contain_caller_wake(waiter, stop)
            .await
            .unwrap_or(Err(StopFailure::Asked(AgentError::SubmissionUnresolved)))
    }
}
