use async_trait::async_trait;
use nessa_contract_sessions::methods::{
    ProjectsMarkSteersEvaluated, ProjectsMarkSteersEvaluatedError, ScorecardGetOverview,
    ScorecardGetOverviewError, ScorecardListMoreRuns, ScorecardListMoreRunsError,
    ScorecardListMoreSteers, ScorecardListMoreSteersError, ScorecardListMoreTools,
    ScorecardListMoreToolsError, ScorecardListRules, ScorecardListRulesError, ScorecardListRuns,
    ScorecardListRunsError, ScorecardListSteers, ScorecardListSteersError, ScorecardListTools,
    ScorecardListToolsError, ScorecardSendSteers, ScorecardSendSteersError,
};
use nessa_contract_sessions::shapes::{
    ProjectsMarkSteersEvaluatedParams, ProjectsMarkSteersEvaluatedResult,
    ScorecardGetOverviewParams, ScorecardListMoreRunsParams, ScorecardListMoreRunsResult,
    ScorecardListMoreSteersParams, ScorecardListMoreSteersResult, ScorecardListMoreToolsParams,
    ScorecardListMoreToolsResult, ScorecardListRulesParams, ScorecardListRulesResult,
    ScorecardListRunsParams, ScorecardListRunsResult, ScorecardListSteersParams,
    ScorecardListSteersResult, ScorecardListToolsParams, ScorecardListToolsResult,
    ScorecardOverview as WireOverview, ScorecardSendSteersParams, ScorecardSendSteersResult,
};
use nessa_conversation::application::{ConversationCaller, ScorecardSteerSend};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::{Applied, Method, ReadBack, Reason, SharedRefusal};
use nessa_session_view::domain::ConversationId;

use crate::wire::{
    domain_section_id, domain_steer_ask, domain_steer_place, domain_tool_ask,
    wire_more_runs_result, wire_more_steers_result, wire_more_tools_result, wire_overview,
    wire_rules_result, wire_runs_result, wire_steers_result, wire_tools_result,
};
use crate::{Failed, ScorecardArea};

fn reason<E: ReadBack>(code: &str) -> Reason<E> {
    E::from_wire(code, None).map_or_else(
        || {
            let shared = match code {
                "capabilities_refused" | "owner_required" => SharedRefusal::NotAllowed,
                other => SharedRefusal::from_code(other).unwrap_or(SharedRefusal::Unavailable),
            };
            Reason::Shared(shared)
        },
        Reason::Own,
    )
}

fn refused<E: ReadBack>(Failed { code, applied }: Failed) -> Refused<E> {
    let reason = reason(code.as_str());
    match applied {
        Applied::No => Refused::nothing_done(reason),
        Applied::Unknown => Refused::maybe_done(reason),
    }
}

fn parse_limit<E: ReadBack>(limit: u64) -> Result<u32, Refused<E>> {
    u32::try_from(limit).map_err(|_| Refused::Shared(SharedRefusal::InvalidRequest))
}

impl ScorecardArea {
    async fn opened_read<M: Method>(
        &self,
        caller: &Caller,
        chat: &str,
        request: &str,
    ) -> Result<(ConversationId, ConversationCaller), Refused<M::Error>>
    where
        M::Error: ReadBack,
    {
        let chat = ConversationId::new(chat)
            .map_err(|_| Refused::Shared(SharedRefusal::InvalidRequest))?;
        let by = self
            .door
            .open_read(M::NAME, caller, &chat, request.to_owned())
            .await
            .map_err(|code| Refused::nothing_done(reason(code)))?;
        Ok((chat, by))
    }

    async fn opened_write<M: Method>(
        &self,
        caller: &Caller,
        chat: &str,
        request: &str,
    ) -> Result<(ConversationId, ConversationCaller), Refused<M::Error>>
    where
        M::Error: ReadBack,
    {
        let chat = ConversationId::new(chat)
            .map_err(|_| Refused::Shared(SharedRefusal::InvalidRequest))?;
        let by = self
            .door
            .open_write(M::NAME, caller, &chat, request.to_owned())
            .await
            .map_err(|code| Refused::nothing_done(reason(code)))?;
        Ok((chat, by))
    }
}

#[async_trait]
impl Handle<ScorecardGetOverview> for ScorecardArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ScorecardGetOverviewParams,
    ) -> Result<WireOverview, Refused<ScorecardGetOverviewError>> {
        let (chat, by) = self
            .opened_read::<ScorecardGetOverview>(caller, &params.session_id, caller.frame())
            .await?;
        let out = self.scorecard.overview(by, chat).await.map_err(refused)?;
        Ok(wire_overview(out))
    }
}

#[async_trait]
impl Handle<ScorecardListTools> for ScorecardArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ScorecardListToolsParams,
    ) -> Result<ScorecardListToolsResult, Refused<ScorecardListToolsError>> {
        let limit = parse_limit(params.limit)?;
        let (chat, by) = self
            .opened_read::<ScorecardListTools>(caller, &params.session_id, caller.frame())
            .await?;
        let out = self
            .scorecard
            .tools(by, chat, domain_tool_ask(params.ask), limit)
            .await
            .map_err(refused)?;
        Ok(wire_tools_result(out))
    }
}

#[async_trait]
impl Handle<ScorecardListMoreTools> for ScorecardArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ScorecardListMoreToolsParams,
    ) -> Result<ScorecardListMoreToolsResult, Refused<ScorecardListMoreToolsError>> {
        let limit = parse_limit(params.limit)?;
        let (chat, by) = self
            .opened_read::<ScorecardListMoreTools>(caller, &params.session_id, caller.frame())
            .await?;
        let out = self
            .scorecard
            .more_tools(
                by,
                chat,
                domain_tool_ask(params.ask),
                domain_section_id(params.section),
                params.after,
                limit,
            )
            .await
            .map_err(refused)?;
        Ok(wire_more_tools_result(out))
    }
}

#[async_trait]
impl Handle<ScorecardListRuns> for ScorecardArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ScorecardListRunsParams,
    ) -> Result<ScorecardListRunsResult, Refused<ScorecardListRunsError>> {
        let limit = parse_limit(params.limit)?;
        let (chat, by) = self
            .opened_read::<ScorecardListRuns>(caller, &params.session_id, caller.frame())
            .await?;
        let out = self
            .scorecard
            .runs(by, chat, params.group_key, limit)
            .await
            .map_err(refused)?;
        Ok(wire_runs_result(out))
    }
}

#[async_trait]
impl Handle<ScorecardListMoreRuns> for ScorecardArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ScorecardListMoreRunsParams,
    ) -> Result<ScorecardListMoreRunsResult, Refused<ScorecardListMoreRunsError>> {
        let limit = parse_limit(params.limit)?;
        let (chat, by) = self
            .opened_read::<ScorecardListMoreRuns>(caller, &params.session_id, caller.frame())
            .await?;
        let out = self
            .scorecard
            .more_runs(by, chat, params.group_key, params.after, limit)
            .await
            .map_err(refused)?;
        Ok(wire_more_runs_result(out))
    }
}

#[async_trait]
impl Handle<ScorecardListRules> for ScorecardArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ScorecardListRulesParams,
    ) -> Result<ScorecardListRulesResult, Refused<ScorecardListRulesError>> {
        let (chat, by) = self
            .opened_read::<ScorecardListRules>(caller, &params.session_id, caller.frame())
            .await?;
        let out = self.scorecard.rules(by, chat).await.map_err(refused)?;
        Ok(wire_rules_result(out))
    }
}

#[async_trait]
impl Handle<ScorecardListSteers> for ScorecardArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ScorecardListSteersParams,
    ) -> Result<ScorecardListSteersResult, Refused<ScorecardListSteersError>> {
        let limit = parse_limit(params.limit)?;
        let (chat, by) = self
            .opened_read::<ScorecardListSteers>(caller, &params.session_id, caller.frame())
            .await?;
        let out = self
            .scorecard
            .steers(by, chat, domain_steer_ask(params.ask), limit)
            .await
            .map_err(refused)?;
        Ok(wire_steers_result(out))
    }
}

#[async_trait]
impl Handle<ScorecardListMoreSteers> for ScorecardArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ScorecardListMoreSteersParams,
    ) -> Result<ScorecardListMoreSteersResult, Refused<ScorecardListMoreSteersError>> {
        let limit = parse_limit(params.limit)?;
        let (chat, by) = self
            .opened_read::<ScorecardListMoreSteers>(caller, &params.session_id, caller.frame())
            .await?;
        let out = self
            .scorecard
            .more_steers(by, chat, domain_steer_ask(params.ask), params.after, limit)
            .await
            .map_err(refused)?;
        Ok(wire_more_steers_result(out))
    }
}

#[async_trait]
impl Handle<ScorecardSendSteers> for ScorecardArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ScorecardSendSteersParams,
    ) -> Result<ScorecardSendSteersResult, Refused<ScorecardSendSteersError>> {
        let (chat, by) = self
            .opened_write::<ScorecardSendSteers>(caller, &params.session_id, &params.request_id)
            .await?;
        let session_id = self
            .scorecard
            .send_steers(
                by,
                chat,
                ScorecardSteerSend {
                    request_id: params.request_id,
                    steer_ids: params.steer_ids,
                    prompt: params.prompt,
                    agent_id: params.agent_id,
                    place: domain_steer_place(params.place),
                },
            )
            .await
            .map_err(refused)?;
        Ok(ScorecardSendSteersResult { session_id })
    }
}

#[async_trait]
impl Handle<ProjectsMarkSteersEvaluated> for ScorecardArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ProjectsMarkSteersEvaluatedParams,
    ) -> Result<ProjectsMarkSteersEvaluatedResult, Refused<ProjectsMarkSteersEvaluatedError>> {
        let by = self
            .door
            .open_project_write(ProjectsMarkSteersEvaluated::NAME, caller, params.request_id)
            .await
            .map_err(|code| Refused::nothing_done(reason(code)))?;
        let marked = self
            .scorecard
            .mark_steers_evaluated(by, params.project_id, params.steer_ids)
            .await
            .map_err(refused)?;
        Ok(ProjectsMarkSteersEvaluatedResult {
            marked: u64::from(marked),
        })
    }
}
