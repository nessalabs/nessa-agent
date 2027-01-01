#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod answers;
#[cfg(feature = "contract-tests")]
pub mod contract_tests;
mod conversation_service;
mod handlers;
#[cfg(feature = "contract-tests")]
pub mod stand_ins;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_agent_domain::agent_execution::prompts::ViewId;
use nessa_contract_sessions::methods::{
    ProjectToolsAnswerSuggestion, ProjectToolsGet, ProjectToolsSet, ProjectToolsSetSuggestions,
};
use nessa_conversation::application::ConversationCaller;
use nessa_conversation::domain::{ChannelId, ProjectTool, ToolSettings, ToolWay};
use nessa_gateway_frame::Routes;

pub use conversation_service::ServiceToolChoices;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolsFailed {
    ChannelNotFound,
    NotAsked,
    NotNamed,
    NotConfigured,
    Unavailable,
}

#[async_trait]
pub trait ToolChoices: Send + Sync {
    async fn read(
        &self,
        by: ConversationCaller,
        channel: Option<ChannelId>,
    ) -> Result<ToolSettings, ToolsFailed>;

    async fn choose(
        &self,
        by: ConversationCaller,
        channel: Option<ChannelId>,
        tool: ProjectTool,
        way: Option<ToolWay>,
    ) -> Result<ToolSettings, ToolsFailed>;

    async fn let_suggest(
        &self,
        by: ConversationCaller,
        on: bool,
    ) -> Result<ToolSettings, ToolsFailed>;

    async fn answer(
        &self,
        by: ConversationCaller,
        channel: ChannelId,
        view: ViewId,
        added: Vec<ProjectTool>,
    ) -> Result<ToolSettings, ToolsFailed>;
}

pub struct ProjectToolsArea {
    pub tools: Arc<dyn ToolChoices>,
}

impl ProjectToolsArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<ProjectToolsGet, _>(&area)
            .on::<ProjectToolsSet, _>(&area)
            .on::<ProjectToolsSetSuggestions, _>(&area)
            .on::<ProjectToolsAnswerSuggestion, _>(&area)
    }
}
