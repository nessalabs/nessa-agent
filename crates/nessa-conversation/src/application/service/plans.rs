use super::ConversationService;
use crate::application::AgentToolSource;
use nessa_sdk::application::agent_execution::sessions::{PlanRecordError, PlanSteps};

/// Why `update_plan` did not record a plan.
#[derive(Debug)]
pub enum PlanWriteError {
    /// The conversation is not open here, so its history is not held.
    Unavailable,
    /// Recorded, but not yet saved: the next save carries it.
    NotSaved,
}

impl PlanWriteError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Unavailable => "plan_unavailable",
            Self::NotSaved => "plan_not_saved",
        }
    }
}

impl ConversationService {
    /// Record `steps`, a plan the host's `update_plan` accepted, as the plan
    /// of the conversation `source` admitted, for its turn. The record is the
    /// one fact the view reads the plan from.
    pub async fn agent_record_plan(
        &self,
        source: &AgentToolSource,
        steps: String,
    ) -> Result<u64, PlanWriteError> {
        let steps = PlanSteps::new(steps).map_err(|_| PlanWriteError::Unavailable)?;
        let live = self
            .live(&source.source)
            .await
            .ok_or(PlanWriteError::Unavailable)?;
        let recorded = live
            .agent
            .session_manager()
            .record_plan(source.execution.clone(), steps)
            .await;
        self.inner.live_changes.publish(&source.source);
        match recorded {
            Ok(record) => Ok(record.sequence),
            Err(PlanRecordError::Storage(_)) => Err(PlanWriteError::NotSaved),
            Err(PlanRecordError::NotLoaded | PlanRecordError::UnknownTurn) => {
                Err(PlanWriteError::Unavailable)
            }
        }
    }
}
