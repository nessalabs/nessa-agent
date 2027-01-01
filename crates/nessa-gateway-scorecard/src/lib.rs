#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod conversation_service;
mod handlers;
mod wire;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_sessions::methods::{
    ProjectsMarkSteersEvaluated, ScorecardGetOverview, ScorecardListMoreRuns,
    ScorecardListMoreSteers, ScorecardListMoreTools, ScorecardListRules, ScorecardListRuns,
    ScorecardListSteers, ScorecardListTools, ScorecardSendSteers,
};
use nessa_conversation::application::{
    ConversationCaller, ConversationFuture, ScorecardOverview, ScorecardPart, ScorecardRule,
    ScorecardSteer, ScorecardSteerAsk, ScorecardSteerSend, ScorecardToolAsk, ScorecardToolGroup,
    ScorecardToolRun, ScorecardToolSection, ScorecardToolSectionId, SessionCostReader,
    GRANT_READER_SURFACE,
};
use nessa_gateway_frame::{AdmittedAs, Caller, Routes};
use nessa_model_egress::application::{RowQuery, UsageRead};
use nessa_product_values::shapes::SessionErrorCode;
use nessa_product_values::Applied;
use nessa_session_view::domain::ConversationId;

pub use conversation_service::ServiceScorecard;

pub fn session_costs(usage: Option<Arc<dyn UsageRead>>) -> Option<Arc<dyn SessionCostReader>> {
    usage.map(|u| Arc::new(EgressSessionCosts(u)) as _)
}

pub struct EgressSessionCosts(pub Arc<dyn UsageRead>);

impl SessionCostReader for EgressSessionCosts {
    fn conversation_cost_micros<'a>(
        &'a self,
        organization_id: &'a nessa_auth_ports::domain::OrganizationId,
        conversation_id: &'a ConversationId,
    ) -> ConversationFuture<'a, Option<u64>> {
        Box::pin(async move {
            let mut cursor = None;
            let mut total = 0u64;
            let mut saw = false;
            let mut complete = false;
            for _ in 0..32 {
                let Ok(page) = self
                    .0
                    .rows(&RowQuery {
                        from_ms: 0,
                        to_ms: i64::MAX as u64,
                        conversation: Some(conversation_id.to_string()),
                        owning_group: None,
                        organization: Some(organization_id.as_str().to_owned()),
                        cursor,
                        limit: 500,
                    })
                    .await
                else {
                    return Ok(None);
                };
                for row in &page.rows {
                    saw = true;
                    total = total.saturating_add(u64::try_from(row.cost.get()).unwrap_or(0));
                }
                match page.next {
                    Some(next) => cursor = Some(next),
                    None => {
                        complete = true;
                        break;
                    }
                }
            }
            if !complete {
                return Ok(None);
            }
            Ok(saw.then_some(total))
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Failed {
    pub code: SessionErrorCode,
    pub applied: Applied,
}

#[async_trait]
pub trait OpensScorecard: Send + Sync {
    async fn open_chat(
        &self,
        _method: &'static str,
        _caller: &Caller,
        _chat: &ConversationId,
        _request_id: String,
    ) -> Result<ConversationCaller, &'static str> {
        Err("not_allowed")
    }

    async fn may_read_chat(
        &self,
        _caller: &Caller,
        _chat: &ConversationId,
    ) -> Result<(), &'static str> {
        Err("not_allowed")
    }

    async fn open_read(
        &self,
        method: &'static str,
        caller: &Caller,
        chat: &ConversationId,
        request_id: String,
    ) -> Result<ConversationCaller, &'static str> {
        match caller.admitted_as() {
            AdmittedAs::Owner | AdmittedAs::App { .. } => {
                self.open_chat(method, caller, chat, request_id).await
            }
            AdmittedAs::Grant { .. } | AdmittedAs::Share { .. } => {
                self.may_read_chat(caller, chat).await?;
                let mut acting = ConversationCaller::signed_in(caller.session(), request_id);
                acting.surface_id = GRANT_READER_SURFACE.to_owned();
                Ok(acting)
            }
            AdmittedAs::Visitor { .. } => Err("not_allowed"),
        }
    }

    async fn open_write(
        &self,
        method: &'static str,
        caller: &Caller,
        chat: &ConversationId,
        request_id: String,
    ) -> Result<ConversationCaller, &'static str> {
        self.open_chat(method, caller, chat, request_id).await
    }

    async fn open_project_write(
        &self,
        _method: &'static str,
        caller: &Caller,
        request_id: String,
    ) -> Result<ConversationCaller, &'static str> {
        match caller.admitted_as() {
            AdmittedAs::Owner | AdmittedAs::App { .. } => {
                Ok(ConversationCaller::signed_in(caller.session(), request_id))
            }
            _ => Err("not_allowed"),
        }
    }
}

#[async_trait]
pub trait ScorecardBackend: Send + Sync {
    async fn overview(
        &self,
        by: ConversationCaller,
        chat: ConversationId,
    ) -> Result<ScorecardOverview, Failed>;

    async fn tools(
        &self,
        by: ConversationCaller,
        chat: ConversationId,
        ask: ScorecardToolAsk,
        limit: u32,
    ) -> Result<Vec<ScorecardToolSection>, Failed>;

    async fn more_tools(
        &self,
        by: ConversationCaller,
        chat: ConversationId,
        ask: ScorecardToolAsk,
        section: ScorecardToolSectionId,
        after: String,
        limit: u32,
    ) -> Result<ScorecardPart<ScorecardToolGroup>, Failed>;

    async fn runs(
        &self,
        by: ConversationCaller,
        chat: ConversationId,
        group_key: String,
        limit: u32,
    ) -> Result<ScorecardPart<ScorecardToolRun>, Failed>;

    async fn more_runs(
        &self,
        by: ConversationCaller,
        chat: ConversationId,
        group_key: String,
        after: String,
        limit: u32,
    ) -> Result<ScorecardPart<ScorecardToolRun>, Failed>;

    async fn rules(
        &self,
        by: ConversationCaller,
        chat: ConversationId,
    ) -> Result<Vec<ScorecardRule>, Failed>;

    async fn steers(
        &self,
        by: ConversationCaller,
        chat: ConversationId,
        ask: ScorecardSteerAsk,
        limit: u32,
    ) -> Result<ScorecardPart<ScorecardSteer>, Failed>;

    async fn more_steers(
        &self,
        by: ConversationCaller,
        chat: ConversationId,
        ask: ScorecardSteerAsk,
        after: String,
        limit: u32,
    ) -> Result<ScorecardPart<ScorecardSteer>, Failed>;

    async fn send_steers(
        &self,
        by: ConversationCaller,
        chat: ConversationId,
        send: ScorecardSteerSend,
    ) -> Result<String, Failed>;

    async fn mark_steers_evaluated(
        &self,
        by: ConversationCaller,
        project_id: Option<String>,
        steer_ids: Vec<String>,
    ) -> Result<u32, Failed>;
}

pub struct ScorecardArea {
    pub door: Arc<dyn OpensScorecard>,
    pub scorecard: Arc<dyn ScorecardBackend>,
}

impl ScorecardArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<ScorecardGetOverview, _>(&area)
            .on::<ScorecardListTools, _>(&area)
            .on::<ScorecardListMoreTools, _>(&area)
            .on::<ScorecardListRuns, _>(&area)
            .on::<ScorecardListMoreRuns, _>(&area)
            .on::<ScorecardListRules, _>(&area)
            .on::<ScorecardListSteers, _>(&area)
            .on::<ScorecardListMoreSteers, _>(&area)
            .on::<ScorecardSendSteers, _>(&area)
            .on::<ProjectsMarkSteersEvaluated, _>(&area)
    }
}
