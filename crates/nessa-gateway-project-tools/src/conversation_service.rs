use async_trait::async_trait;
use nessa_agent_domain::agent_execution::prompts::ViewId;
use nessa_contract_sessions::methods::{
    ProjectToolsAnswerSuggestion, ProjectToolsGet, ProjectToolsSet, ProjectToolsSetSuggestions,
};
use nessa_conversation::application::{
    error_code, refusal_causes, ConversationCaller, ConversationError, ConversationService,
};
use nessa_conversation::domain::{ChannelId, ProjectTool, ToolSettings, ToolWay};
use nessa_product_values::Method;

use crate::{ToolChoices, ToolsFailed};

pub struct ServiceToolChoices(pub Option<ConversationService>);

impl ServiceToolChoices {
    fn service(&self) -> Result<&ConversationService, ToolsFailed> {
        self.0.as_ref().ok_or(ToolsFailed::NotConfigured)
    }
}

fn failed(method: &'static str) -> impl FnOnce(ConversationError) -> ToolsFailed {
    move |error| {
        tracing::warn!(
            method,
            code = error_code(&error).as_str(),
            causes = %refusal_causes(&error),
            "conversation command refusal causes",
        );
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
        let read = self.service()?.tools(&by, channel).await;
        read.map_err(failed(ProjectToolsGet::NAME))
    }

    async fn choose(
        &self,
        by: ConversationCaller,
        channel: Option<ChannelId>,
        tool: ProjectTool,
        way: Option<ToolWay>,
    ) -> Result<ToolSettings, ToolsFailed> {
        let chose = self.service()?.set_tool_way(&by, channel, tool, way).await;
        chose.map_err(failed(ProjectToolsSet::NAME))
    }

    async fn let_suggest(
        &self,
        by: ConversationCaller,
        on: bool,
    ) -> Result<ToolSettings, ToolsFailed> {
        let kept = self.service()?.set_tool_suggestions(&by, on).await;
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
            .service()?
            .answer_tool_suggestion(&by, channel, view, added)
            .await;
        answered.map_err(failed(ProjectToolsAnswerSuggestion::NAME))
    }
}
