use super::super::ConversationService;
use nessa_agent_domain::agent_execution::executions::ExecutionId;
use nessa_agent_engine::handles::StopError;
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use nessa_agent_ports::agent_execution::sessions::{HostTurnOutcome, TurnOutcomeError};
use nessa_conversation_core::ConversationId;
use uuid::Uuid;

/// What became of a host's word on how a turn ended.
#[derive(Debug, Eq, PartialEq)]
pub enum TurnOutcomeWrite {
    /// The turn holds the outcome, saved, and is being stopped if it still runs.
    Recorded,
    /// Held on the turn, not yet saved: the next save carries it.
    NotSaved,
    /// The conversation is not open here or does not hold the turn.
    Unavailable,
}

impl ConversationService {
    /// Record `outcome`, the host's word on how `turn` of `conversation`
    /// ends, on that turn, then stop the turn if it still runs. The stop runs
    /// on its own task, so the caller is answered once the record is held.
    pub async fn record_turn_outcome(
        &self,
        conversation: &str,
        turn: &str,
        outcome: HostTurnOutcome,
    ) -> TurnOutcomeWrite {
        let (Ok(id), Ok(turn)) = (ConversationId::new(conversation), ExecutionId::new(turn)) else {
            return TurnOutcomeWrite::Unavailable;
        };
        let Some(live) = self.live(&id).await else {
            return TurnOutcomeWrite::Unavailable;
        };
        let recorded = live
            .agent
            .session_manager()
            .record_turn_outcome(turn.clone(), outcome)
            .await;
        self.inner.live_changes.publish(&id);
        let write = match recorded {
            Ok(_) | Err(TurnOutcomeError::Recorded(_)) => TurnOutcomeWrite::Recorded,
            Err(TurnOutcomeError::Storage(error)) => {
                tracing::warn!(%id, %error, "a turn's outcome is held but not saved yet");
                TurnOutcomeWrite::NotSaved
            }
            Err(TurnOutcomeError::NotLoaded | TurnOutcomeError::UnknownTurn) => {
                return TurnOutcomeWrite::Unavailable
            }
        };
        let service = self.clone();
        tokio::spawn(async move {
            let request = Uuid::new_v4().to_string();
            let Ok(actor) = ActionContext::new("gateway", "turn_outcome", request) else {
                return;
            };
            let agent = live.handle.acting_as(actor.into());
            let Some(turn) = agent.turn(turn.as_str()).await else {
                return;
            };
            match turn.stop().await {
                Ok(_) => {}
                Err(StopError::Ended | StopError::Closed | StopError::Unsupported) => return,
                Err(error) => {
                    tracing::warn!(%id, %error, "a turn that ran out of budget could not be stopped");
                }
            }
            service.inner.live_changes.publish(&id);
        });
        write
    }
}
