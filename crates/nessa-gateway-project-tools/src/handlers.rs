use async_trait::async_trait;
use nessa_agent_domain::agent_execution::prompts::ViewId;
use nessa_contract_sessions::methods::{
    ProjectToolsAnswerSuggestion, ProjectToolsAnswerSuggestionError, ProjectToolsGet,
    ProjectToolsGetError, ProjectToolsSet, ProjectToolsSetError, ProjectToolsSetSuggestions,
    ProjectToolsSetSuggestionsError,
};
use nessa_contract_sessions::shapes::{
    ProjectTools, ProjectToolsAnswerSuggestionParams, ProjectToolsGetParams, ProjectToolsSetParams,
    ProjectToolsSetSuggestionsParams,
};
use nessa_conversation::application::ConversationCaller;
use nessa_conversation::domain::ChannelId;
use nessa_gateway_frame::{Caller, Handle, Reason, Refused};
use nessa_product_values::SharedRefusal;

use crate::answers::{answer, tool, way};
use crate::{ProjectToolsArea, ToolsFailed};

fn asked_by(caller: &Caller, action: &str) -> ConversationCaller {
    ConversationCaller::signed_in(caller.session(), action.to_owned())
}

fn invalid<E>() -> Refused<E> {
    Refused::Shared(SharedRefusal::InvalidRequest)
}

fn channel<E>(id: &str) -> Result<ChannelId, Refused<E>> {
    ChannelId::new(id).map_err(|_| invalid())
}

struct Codes<E> {
    not_found: Option<E>,
    not_asked: Option<E>,
    unavailable: fn(Reason<E>) -> Refused<E>,
}

fn refused<E>(failed: ToolsFailed, codes: Codes<E>) -> Refused<E> {
    let because = |code: Option<E>| code.map_or_else(invalid, Refused::Because);
    match failed {
        ToolsFailed::ChannelNotFound => because(codes.not_found),
        ToolsFailed::NotAsked => because(codes.not_asked),
        ToolsFailed::NotNamed => invalid(),
        ToolsFailed::NotConfigured => Refused::Shared(SharedRefusal::Unavailable),
        ToolsFailed::Unavailable => (codes.unavailable)(Reason::Shared(SharedRefusal::Unavailable)),
    }
}

#[async_trait]
impl Handle<ProjectToolsGet> for ProjectToolsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ProjectToolsGetParams,
    ) -> Result<ProjectTools, Refused<ProjectToolsGetError>> {
        let by = asked_by(caller, caller.frame());
        let channel = params.project_id.as_deref().map(channel).transpose()?;
        let read = self.tools.read(by, channel).await;
        read.map(answer).map_err(|failed| {
            refused(
                failed,
                Codes {
                    not_found: Some(ProjectToolsGetError::ProjectNotFound),
                    not_asked: None,
                    unavailable: Refused::nothing_done,
                },
            )
        })
    }
}

#[async_trait]
impl Handle<ProjectToolsSet> for ProjectToolsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ProjectToolsSetParams,
    ) -> Result<ProjectTools, Refused<ProjectToolsSetError>> {
        let by = asked_by(caller, &params.request_id);
        let channel = params.project_id.as_deref().map(channel).transpose()?;
        let chose = self
            .tools
            .choose(by, channel, tool(params.tool), way(params.way))
            .await;
        chose.map(answer).map_err(|failed| {
            refused(
                failed,
                Codes {
                    not_found: Some(ProjectToolsSetError::ProjectNotFound),
                    not_asked: None,
                    unavailable: Refused::maybe_done,
                },
            )
        })
    }
}

#[async_trait]
impl Handle<ProjectToolsSetSuggestions> for ProjectToolsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ProjectToolsSetSuggestionsParams,
    ) -> Result<ProjectTools, Refused<ProjectToolsSetSuggestionsError>> {
        let by = asked_by(caller, &params.request_id);
        let kept = self.tools.let_suggest(by, params.on).await;
        kept.map(answer).map_err(|failed| {
            refused(
                failed,
                Codes {
                    not_found: None,
                    not_asked: None,
                    unavailable: Refused::maybe_done,
                },
            )
        })
    }
}

#[async_trait]
impl Handle<ProjectToolsAnswerSuggestion> for ProjectToolsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ProjectToolsAnswerSuggestionParams,
    ) -> Result<ProjectTools, Refused<ProjectToolsAnswerSuggestionError>> {
        let by = asked_by(caller, &params.request_id);
        let channel = channel(&params.project_id)?;
        let view = ViewId::read(&params.view_id).ok_or_else(invalid)?;
        let added = params.tools.into_iter().map(tool).collect();
        let answered = self.tools.answer(by, channel, view, added).await;
        answered.map(answer).map_err(|failed| {
            refused(
                failed,
                Codes {
                    not_found: Some(ProjectToolsAnswerSuggestionError::ProjectNotFound),
                    not_asked: Some(ProjectToolsAnswerSuggestionError::ViewChanged),
                    unavailable: Refused::maybe_done,
                },
            )
        })
    }
}
