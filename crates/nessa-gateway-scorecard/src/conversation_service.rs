use async_trait::async_trait;
use nessa_contract_sessions::methods::names;
use nessa_conversation::application::{
    error_code, refusal_causes, ConversationCaller, ConversationError, ConversationService,
    ScorecardOverview, ScorecardPart, ScorecardRule, ScorecardSteer, ScorecardSteerAsk,
    ScorecardSteerSend, ScorecardToolAsk, ScorecardToolGroup, ScorecardToolRun,
    ScorecardToolSection, ScorecardToolSectionId,
};
use nessa_conversation::refused_command::{applied, ChatCommand};
use nessa_product_values::shapes::SessionErrorCode;
use nessa_product_values::Applied;
use nessa_session_view::domain::ConversationId;

use crate::{Failed, ScorecardBackend};

pub struct ServiceScorecard(pub Option<ConversationService>);

impl ServiceScorecard {
    fn service(&self) -> Result<&ConversationService, Failed> {
        self.0.as_ref().ok_or(Failed {
            code: SessionErrorCode::NotSupported,
            applied: Applied::No,
        })
    }
}

fn failed(method: &'static str, error: &ConversationError, applied: Applied) -> Failed {
    let code = error_code(error);
    tracing::warn!(
        method,
        code = code.as_str(),
        causes = %refusal_causes(error),
        "scorecard command refusal causes",
    );
    Failed { code, applied }
}

#[async_trait]
impl ScorecardBackend for ServiceScorecard {
    async fn overview(
        &self,
        by: ConversationCaller,
        chat: ConversationId,
    ) -> Result<ScorecardOverview, Failed> {
        self.service()?
            .scorecard_overview(by, chat)
            .await
            .map_err(|e| failed(names::SCORECARD_GET_OVERVIEW, &e, Applied::No))
    }

    async fn tools(
        &self,
        by: ConversationCaller,
        chat: ConversationId,
        ask: ScorecardToolAsk,
        limit: u32,
    ) -> Result<Vec<ScorecardToolSection>, Failed> {
        self.service()?
            .scorecard_tools(by, chat, ask, limit)
            .await
            .map_err(|e| failed(names::SCORECARD_LIST_TOOLS, &e, Applied::No))
    }

    async fn more_tools(
        &self,
        by: ConversationCaller,
        chat: ConversationId,
        ask: ScorecardToolAsk,
        section: ScorecardToolSectionId,
        after: String,
        limit: u32,
    ) -> Result<ScorecardPart<ScorecardToolGroup>, Failed> {
        self.service()?
            .scorecard_more_tools(by, chat, ask, section, after, limit)
            .await
            .map_err(|e| failed(names::SCORECARD_LIST_MORE_TOOLS, &e, Applied::No))
    }

    async fn runs(
        &self,
        by: ConversationCaller,
        chat: ConversationId,
        group_key: String,
        limit: u32,
    ) -> Result<ScorecardPart<ScorecardToolRun>, Failed> {
        self.service()?
            .scorecard_runs(by, chat, group_key, limit)
            .await
            .map_err(|e| failed(names::SCORECARD_LIST_RUNS, &e, Applied::No))
    }

    async fn more_runs(
        &self,
        by: ConversationCaller,
        chat: ConversationId,
        group_key: String,
        after: String,
        limit: u32,
    ) -> Result<ScorecardPart<ScorecardToolRun>, Failed> {
        self.service()?
            .scorecard_more_runs(by, chat, group_key, after, limit)
            .await
            .map_err(|e| failed(names::SCORECARD_LIST_MORE_RUNS, &e, Applied::No))
    }

    async fn rules(
        &self,
        by: ConversationCaller,
        chat: ConversationId,
    ) -> Result<Vec<ScorecardRule>, Failed> {
        self.service()?
            .scorecard_rules(by, chat)
            .await
            .map_err(|e| failed(names::SCORECARD_LIST_RULES, &e, Applied::No))
    }

    async fn steers(
        &self,
        by: ConversationCaller,
        chat: ConversationId,
        ask: ScorecardSteerAsk,
        limit: u32,
    ) -> Result<ScorecardPart<ScorecardSteer>, Failed> {
        self.service()?
            .scorecard_steers(by, chat, ask, limit)
            .await
            .map_err(|e| failed(names::SCORECARD_LIST_STEERS, &e, Applied::No))
    }

    async fn more_steers(
        &self,
        by: ConversationCaller,
        chat: ConversationId,
        ask: ScorecardSteerAsk,
        after: String,
        limit: u32,
    ) -> Result<ScorecardPart<ScorecardSteer>, Failed> {
        self.service()?
            .scorecard_more_steers(by, chat, ask, after, limit)
            .await
            .map_err(|e| failed(names::SCORECARD_LIST_MORE_STEERS, &e, Applied::No))
    }

    async fn send_steers(
        &self,
        by: ConversationCaller,
        chat: ConversationId,
        send: ScorecardSteerSend,
    ) -> Result<String, Failed> {
        self.service()?
            .scorecard_send_steers(by, chat, send)
            .await
            .map_err(|e| {
                failed(
                    names::SCORECARD_SEND_STEERS,
                    &e,
                    applied(ChatCommand::Other, &e),
                )
            })
    }

    async fn mark_steers_evaluated(
        &self,
        by: ConversationCaller,
        project_id: Option<String>,
        steer_ids: Vec<String>,
    ) -> Result<u32, Failed> {
        self.service()?
            .mark_steers_evaluated(by, project_id, steer_ids)
            .await
            .map_err(|e| {
                failed(
                    names::PROJECTS_MARK_STEERS_EVALUATED,
                    &e,
                    applied(ChatCommand::Other, &e),
                )
            })
    }
}
