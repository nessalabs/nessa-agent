use async_trait::async_trait;
use nessa_contract_sessions::methods::{StepAgentsGet, StepAgentsSet};
use nessa_conversation::application::{ConversationCaller, ConversationError, ConversationService};
use nessa_conversation::domain::{ChannelId, StepAgents, StepPick};
use nessa_conversation_core::step_agents::Step;
use nessa_product_values::Method;

use super::told;
use crate::step_agents::{StepAgentChoices, StepsFailed};

pub struct ServiceStepAgents(pub ConversationService);

fn failed(method: &'static str, error: ConversationError) -> StepsFailed {
    told(method, &error);
    match error {
        ConversationError::ChannelNotFound => StepsFailed::ChannelNotFound,
        ConversationError::InvalidInput => StepsFailed::NotOffered,
        _ => StepsFailed::Unavailable,
    }
}

#[async_trait]
impl StepAgentChoices for ServiceStepAgents {
    async fn read(
        &self,
        by: ConversationCaller,
        channel: ChannelId,
    ) -> Result<StepAgents, StepsFailed> {
        self.0
            .step_agents(&by, &channel)
            .await
            .map_err(|error| failed(StepAgentsGet::NAME, error))
    }

    async fn choose(
        &self,
        by: ConversationCaller,
        channel: ChannelId,
        steps: Vec<Step>,
        pick: Option<StepPick>,
    ) -> Result<StepAgents, StepsFailed> {
        self.0
            .set_step_agents(&by, &channel, steps, pick)
            .await
            .map_err(|error| failed(StepAgentsSet::NAME, error))
    }
}
