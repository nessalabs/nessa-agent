use super::ConversationService;
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::sessions::{HostTurnOutcome, TurnOutcomeError};
use nessa_sdk::domain::agent_execution::executions::ExecutionId;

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
        if live.agent.active_execution_id().as_ref() == Some(&turn)
            && live.agent.supports_turn_cancel()
        {
            let service = self.clone();
            tokio::spawn(async move {
                if live.agent.active_execution_id().as_ref() != Some(&turn) {
                    return;
                }
                if let Err(error) = live.agent.cancel_turn(turn).await {
                    tracing::warn!(%id, error = ?error.into_parts().0, "a turn that ran out of budget could not be stopped");
                }
                service.inner.live_changes.publish(&id);
            });
        }
        write
    }
}
