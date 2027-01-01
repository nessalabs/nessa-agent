use async_trait::async_trait;
use nessa_agent_domain::agent_execution::prompts::ViewId;
use nessa_contract_sessions::methods::{
    ProjectToolsAnswerSuggestion, ProjectToolsGet, ProjectToolsSet, ProjectToolsSetSuggestions,
};
use nessa_conversation::application::{ConversationCaller, ConversationError, ConversationService};
use nessa_conversation::domain::{ChannelId, ProjectTool, ToolSettings, ToolWay};
use nessa_product_values::Method;

use super::told;
use crate::project_tools::{ToolChoices, ToolsFailed};

pub struct ServiceToolChoices(pub ConversationService);

fn failed(method: &'static str) -> impl FnOnce(ConversationError) -> ToolsFailed {
    move |error| {
        told(method, &error);
        match error {
            ConversationError::ChannelNotFound => ToolsFailed::ChannelNotFound,
            ConversationError::ViewChanged => ToolsFailed::NotAsked,
            ConversationError::InvalidInput => ToolsFailed::NotNamed,
            _ => ToolsFailed::Unavailable,
        }
    }
}

#[async_trait]
impl ToolChoices for ServiceToolChoices {
    async fn read(
        &self,
        by: ConversationCaller,
        channel: Option<ChannelId>,
    ) -> Result<ToolSettings, ToolsFailed> {
        let read = self.0.tools(&by, channel).await;
        read.map_err(failed(ProjectToolsGet::NAME))
    }

    async fn choose(
        &self,
        by: ConversationCaller,
        channel: Option<ChannelId>,
        tool: ProjectTool,
        way: Option<ToolWay>,
    ) -> Result<ToolSettings, ToolsFailed> {
        let chose = self.0.set_tool_way(&by, channel, tool, way).await;
        chose.map_err(failed(ProjectToolsSet::NAME))
    }

    async fn let_suggest(
        &self,
        by: ConversationCaller,
        on: bool,
    ) -> Result<ToolSettings, ToolsFailed> {
        let kept = self.0.set_tool_suggestions(&by, on).await;
        kept.map_err(failed(ProjectToolsSetSuggestions::NAME))
    }

    async fn answer(
        &self,
        by: ConversationCaller,
        channel: ChannelId,
        view: ViewId,
        added: Vec<ProjectTool>,
    ) -> Result<ToolSettings, ToolsFailed> {
        let answered = self
            .0
            .answer_tool_suggestion(&by, channel, view, added)
            .await;
        answered.map_err(failed(ProjectToolsAnswerSuggestion::NAME))
    }
}
