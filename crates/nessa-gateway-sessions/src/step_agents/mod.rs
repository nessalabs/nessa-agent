mod answers;
mod handlers;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_sessions::methods::{StepAgentsGet, StepAgentsSet};
use nessa_conversation::application::ConversationCaller;
use nessa_conversation::domain::{ChannelId, StepAgents, StepPick};
use nessa_conversation_core::step_agents::Step;
use nessa_gateway_frame::Routes;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepsFailed {
    ChannelNotFound,
    NotOffered,
    NotConfigured,
    Unavailable,
}

#[async_trait]
pub trait StepAgentChoices: Send + Sync {
    async fn read(
        &self,
        by: ConversationCaller,
        channel: ChannelId,
    ) -> Result<StepAgents, StepsFailed>;

    async fn choose(
        &self,
        by: ConversationCaller,
        channel: ChannelId,
        steps: Vec<Step>,
        pick: Option<StepPick>,
    ) -> Result<StepAgents, StepsFailed>;
}

pub struct StepAgentArea {
    pub steps: Arc<dyn StepAgentChoices>,
}

impl StepAgentArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<StepAgentsGet, _>(&area)
            .on::<StepAgentsSet, _>(&area)
    }
}
