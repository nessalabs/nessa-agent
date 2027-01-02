use async_trait::async_trait;
use nessa_contract_sessions::methods::{
    ReviewsRetry, SessionsClose, SessionsReorderTurns, SessionsResetSandbox, SessionsSetAgent,
    SessionsSetApprovalMode, SessionsSetModel, SessionsStartFresh, TurnsRemove,
};
use nessa_contract_sessions::methods::{
    ReviewsRetryError, SessionsCloseError, SessionsReorderTurnsError, SessionsResetSandboxError,
    SessionsStartFreshError, TurnsRemoveError,
};
use nessa_contract_sessions::shapes::{
    ModelChangeEffect, ReviewsRetryParams, SessionReorderOutcome as WireOutcome, SessionSandbox,
    SessionsCloseParams, SessionsReorderTurnsParams, SessionsReorderTurnsResult,
    SessionsResetSandboxParams, SessionsResetSandboxResult, SessionsSetAgentParams,
    SessionsSetAgentResult, SessionsSetApprovalModeParams, SessionsSetApprovalModeResult,
    SessionsSetModelParams, SessionsSetModelResult, SessionsStartFreshParams, TurnsRemoveParams,
};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::shapes::{ApprovalMode as WireMode, SessionMutationResult};
use nessa_product_values::{Method, ReadBack, SharedRefusal};

use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_session_view::view::{ConversationModelChangeEffect, ConversationReorderOutcome};
use nessa_types::agents::AgentId;

use super::{Pressed, RunningArea};
use crate::door::{command, open, NotOpened, Opened};
use crate::refusals::refused;

type Answer<M> = Result<<M as Method>::Answer, Refused<<M as Method>::Error>>;

type Changed<E> = Result<SessionMutationResult, Refused<E>>;

fn changed<E>(request_id: String, applied: bool) -> Changed<E> {
    Ok(SessionMutationResult {
        request_id,
        applied,
    })
}

fn agent<E>(name: &str) -> Result<AgentId, Refused<E>> {
    AgentId::parse(name).ok_or(Refused::Shared(SharedRefusal::InvalidRequest))
}

fn model<E>(name: String) -> Result<ConversationModelId, Refused<E>> {
    ConversationModelId::new(name).map_err(|_| Refused::Shared(SharedRefusal::InvalidRequest))
}

fn wire_effect(effect: ConversationModelChangeEffect) -> ModelChangeEffect {
    match effect {
        ConversationModelChangeEffect::SubsequentResponses => {
            ModelChangeEffect::SubsequentResponses
        }
        ConversationModelChangeEffect::NextTurn => ModelChangeEffect::NextTurn,
    }
}

pub(crate) fn mode(wire: WireMode) -> ConversationApprovalMode {
    match wire {
        WireMode::Ask => ConversationApprovalMode::Ask,
        WireMode::Auto => ConversationApprovalMode::Auto,
        WireMode::Full => ConversationApprovalMode::Full,
    }
}

fn wire_mode(mode: ConversationApprovalMode) -> WireMode {
    match mode {
        ConversationApprovalMode::Ask => WireMode::Ask,
        ConversationApprovalMode::Auto => WireMode::Auto,
        ConversationApprovalMode::Full => WireMode::Full,
    }
}

fn switched_to(
    request_id: String,
    mode: Option<ConversationApprovalMode>,
) -> SessionsSetAgentResult {
    SessionsSetAgentResult {
        request_id,
        applied: mode.is_some(),
        approval_mode: mode.map(wire_mode),
    }
}

fn wire_outcome(outcome: ConversationReorderOutcome) -> WireOutcome {
    match outcome {
        ConversationReorderOutcome::Applied => WireOutcome::Applied,
        ConversationReorderOutcome::Unchanged => WireOutcome::Unchanged,
        ConversationReorderOutcome::QueueChanged => WireOutcome::QueueChanged,
        ConversationReorderOutcome::PriorityConflict => WireOutcome::PriorityConflict,
    }
}

impl RunningArea {
    async fn opened<M: Method>(
        &self,
        caller: &Caller,
        chat: &str,
        request_id: &str,
    ) -> Result<Opened, Refused<M::Error>>
    where
        M::Error: ReadBack,
    {
        open::<M>(self.door.as_ref(), caller, chat, request_id)
            .await
            .map_err(NotOpened::told)
    }
}

#[async_trait]
impl Handle<SessionsSetModel> for RunningArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionsSetModelParams,
    ) -> Answer<SessionsSetModel> {
        let (chat, request) = (&params.session_id, params.request_id);
        let chat = self
            .opened::<SessionsSetModel>(caller, chat, &request)
            .await?;
        let only_on = params.agent.as_deref().map(agent).transpose()?;
        let set = self
            .runs
            .set_model(chat, only_on, model(params.model)?)
            .await;
        let selected = set.map_err(refused)?;
        Ok(SessionsSetModelResult {
            request_id: request,
            model: selected.model.as_str().to_owned(),
            approval_mode: wire_mode(selected.approval_mode),
            effect: wire_effect(selected.effect),
        })
    }
}

#[async_trait]
impl Handle<SessionsSetAgent> for RunningArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionsSetAgentParams,
    ) -> Answer<SessionsSetAgent> {
        let (chat, request) = (&params.session_id, params.request_id);
        let chat = self
            .opened::<SessionsSetAgent>(caller, chat, &request)
            .await?;
        let (agent, model) = (agent(&params.agent)?, model(params.model)?);
        let switched = self.runs.switch_agent(chat, agent, model).await;
        Ok(switched_to(request, switched.map_err(refused)?))
    }
}

#[async_trait]
impl Handle<SessionsSetApprovalMode> for RunningArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionsSetApprovalModeParams,
    ) -> Answer<SessionsSetApprovalMode> {
        let (chat, request) = (&params.session_id, params.request_id);
        let chat = self
            .opened::<SessionsSetApprovalMode>(caller, chat, &request)
            .await?;
        let set = self.runs.set_approval_mode(chat, mode(params.mode)).await;
        Ok(SessionsSetApprovalModeResult {
            request_id: request,
            mode: wire_mode(set.map_err(refused)?),
        })
    }
}

#[async_trait]
impl Handle<SessionsStartFresh> for RunningArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionsStartFreshParams,
    ) -> Changed<SessionsStartFreshError> {
        let (chat, request) = (&params.session_id, params.request_id);
        let chat = self
            .opened::<SessionsStartFresh>(caller, chat, &request)
            .await?;
        changed(request, self.runs.start_fresh(chat).await.map_err(refused)?)
    }
}

#[async_trait]
impl Handle<SessionsResetSandbox> for RunningArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionsResetSandboxParams,
    ) -> Result<SessionsResetSandboxResult, Refused<SessionsResetSandboxError>> {
        let (chat, request) = (&params.session_id, params.request_id);
        let chat = self
            .opened::<SessionsResetSandbox>(caller, chat, &request)
            .await?;
        let reset = self.runs.reset_sandbox(chat, params.if_lease).await;
        let sandbox = reset.map_err(refused)?;
        Ok(SessionsResetSandboxResult {
            request_id: request,
            sandbox: SessionSandbox {
                state: sandbox.state.to_owned(),
                generation: sandbox.generation,
                since_ms: sandbox.since_ms,
                wake_budget_ms: sandbox.wake_budget_ms,
            },
        })
    }
}

#[async_trait]
impl Handle<SessionsReorderTurns> for RunningArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionsReorderTurnsParams,
    ) -> Result<SessionsReorderTurnsResult, Refused<SessionsReorderTurnsError>> {
        let (chat, request) = (&params.session_id, params.request_id);
        let chat = self
            .opened::<SessionsReorderTurns>(caller, chat, &request)
            .await?;
        let moved = self.turns.reorder(chat, params.turn_ids).await;
        Ok(SessionsReorderTurnsResult {
            request_id: request,
            outcome: wire_outcome(moved.map_err(refused)?),
        })
    }
}

#[async_trait]
impl Handle<ReviewsRetry> for RunningArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ReviewsRetryParams,
    ) -> Changed<ReviewsRetryError> {
        let (chat, request) = (&params.session_id, params.request_id);
        let asked = command::<ReviewsRetry>(self.door.as_ref(), caller, chat, &request)
            .await
            .map_err(NotOpened::told)?;
        let by = Pressed {
            chat: asked.chat,
            started: asked.started,
            offers_remember: self.standings.may_remember(caller).await,
        };
        let asked = self.turns.ask_again(by, params.turn_id).await;
        asked.map_err(refused)?;
        changed(request, true)
    }
}

#[async_trait]
impl Handle<TurnsRemove> for RunningArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: TurnsRemoveParams,
    ) -> Changed<TurnsRemoveError> {
        let (chat, request) = (&params.session_id, params.request_id);
        let chat = self.opened::<TurnsRemove>(caller, chat, &request).await?;
        let removed = self.turns.remove(chat, params.turn_id).await;
        changed(request, removed.map_err(refused)?)
    }
}

#[async_trait]
impl Handle<SessionsClose> for RunningArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionsCloseParams,
    ) -> Changed<SessionsCloseError> {
        let (chat, request) = (&params.session_id, params.request_id);
        let chat = self.opened::<SessionsClose>(caller, chat, &request).await?;
        self.turns.close(chat).await.map_err(refused)?;
        changed(request, true)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn spec_model_070_switch_agent_result_applied_and_not_applied() {
        for (mode, expected) in [
            (None, json!({ "requestId": "switch", "applied": false })),
            (
                Some(ConversationApprovalMode::Ask),
                json!({ "requestId": "switch", "applied": true, "approvalMode": "ask" }),
            ),
            (
                Some(ConversationApprovalMode::Auto),
                json!({ "requestId": "switch", "applied": true, "approvalMode": "auto" }),
            ),
            (
                Some(ConversationApprovalMode::Full),
                json!({ "requestId": "switch", "applied": true, "approvalMode": "full" }),
            ),
        ] {
            let answer = switched_to("switch".to_owned(), mode);
            assert_eq!(serde_json::to_value(answer).unwrap(), expected);
        }
    }
}
