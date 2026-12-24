use async_trait::async_trait;
use nessa_contract_sessions::methods::{
    ConversationClose, ConversationRemove, ConversationReorder, ConversationResetSandbox,
    ConversationSetApprovalMode, ConversationSetModel, ConversationStartFresh,
    ConversationSwitchAgent,
};
use nessa_contract_sessions::methods::{
    ConversationCloseError, ConversationRemoveError, ConversationReorderError,
    ConversationResetSandboxError, ConversationStartFreshError,
};
use nessa_contract_sessions::shapes::{
    ConversationCloseParams, ConversationRemoveParams, ConversationReorderOutcome as WireOutcome,
    ConversationReorderParams, ConversationReorderResult, ConversationResetSandboxParams,
    ConversationResetSandboxResult, ConversationSandbox, ConversationSetApprovalModeParams,
    ConversationSetApprovalModeResult, ConversationSetModelParams, ConversationSetModelResult,
    ConversationStartFreshParams, ConversationSwitchAgentParams, ConversationSwitchAgentResult,
    ModelChangeEffect,
};
use nessa_conversation::application::AccessAction;
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::shapes::{ApprovalMode as WireMode, ConversationMutationResult};
use nessa_product_values::{Method, ReadBack, SharedRefusal};

use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_session_view::view::{ConversationModelChangeEffect, ConversationReorderOutcome};
use nessa_types::agents::AgentId;

use super::RunningArea;
use crate::door::{open, NotOpened, Opened};
use crate::refusals::refused;

type Answer<M> = Result<<M as Method>::Answer, Refused<<M as Method>::Error>>;

type Changed<E> = Result<ConversationMutationResult, Refused<E>>;

fn changed<E>(request_id: String, applied: bool) -> Changed<E> {
    Ok(ConversationMutationResult {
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
) -> ConversationSwitchAgentResult {
    ConversationSwitchAgentResult {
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
        let when_deleted = AccessAction::Act;
        open::<M>(self.door.as_ref(), caller, chat, request_id, when_deleted)
            .await
            .map_err(NotOpened::told)
    }
}

#[async_trait]
impl Handle<ConversationSetModel> for RunningArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationSetModelParams,
    ) -> Answer<ConversationSetModel> {
        let (chat, request) = (&params.conversation_id, params.request_id);
        let chat = self
            .opened::<ConversationSetModel>(caller, chat, &request)
            .await?;
        let only_on = params.agent.as_deref().map(agent).transpose()?;
        let set = self
            .runs
            .set_model(chat, only_on, model(params.model)?)
            .await;
        let selected = set.map_err(refused)?;
        Ok(ConversationSetModelResult {
            request_id: request,
            model: selected.model.as_str().to_owned(),
            approval_mode: wire_mode(selected.approval_mode),
            effect: wire_effect(selected.effect),
        })
    }
}

#[async_trait]
impl Handle<ConversationSwitchAgent> for RunningArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationSwitchAgentParams,
    ) -> Answer<ConversationSwitchAgent> {
        let (chat, request) = (&params.conversation_id, params.request_id);
        let chat = self
            .opened::<ConversationSwitchAgent>(caller, chat, &request)
            .await?;
        let (agent, model) = (agent(&params.agent)?, model(params.model)?);
        let switched = self.runs.switch_agent(chat, agent, model).await;
        Ok(switched_to(request, switched.map_err(refused)?))
    }
}

#[async_trait]
impl Handle<ConversationSetApprovalMode> for RunningArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationSetApprovalModeParams,
    ) -> Answer<ConversationSetApprovalMode> {
        let (chat, request) = (&params.conversation_id, params.request_id);
        let chat = self
            .opened::<ConversationSetApprovalMode>(caller, chat, &request)
            .await?;
        let set = self.runs.set_approval_mode(chat, mode(params.mode)).await;
        Ok(ConversationSetApprovalModeResult {
            request_id: request,
            mode: wire_mode(set.map_err(refused)?),
        })
    }
}

#[async_trait]
impl Handle<ConversationStartFresh> for RunningArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationStartFreshParams,
    ) -> Changed<ConversationStartFreshError> {
        let (chat, request) = (&params.conversation_id, params.request_id);
        let chat = self
            .opened::<ConversationStartFresh>(caller, chat, &request)
            .await?;
        changed(request, self.runs.start_fresh(chat).await.map_err(refused)?)
    }
}

#[async_trait]
impl Handle<ConversationResetSandbox> for RunningArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationResetSandboxParams,
    ) -> Result<ConversationResetSandboxResult, Refused<ConversationResetSandboxError>> {
        let (chat, request) = (&params.conversation_id, params.request_id);
        let chat = self
            .opened::<ConversationResetSandbox>(caller, chat, &request)
            .await?;
        let reset = self.runs.reset_sandbox(chat, params.expected_lease).await;
        let sandbox = reset.map_err(refused)?;
        Ok(ConversationResetSandboxResult {
            request_id: request,
            sandbox: ConversationSandbox {
                state: sandbox.state.to_owned(),
                generation: sandbox.generation,
                since_ms: sandbox.since_ms,
                wake_budget_ms: sandbox.wake_budget_ms,
            },
        })
    }
}

#[async_trait]
impl Handle<ConversationReorder> for RunningArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationReorderParams,
    ) -> Result<ConversationReorderResult, Refused<ConversationReorderError>> {
        let (chat, request) = (&params.conversation_id, params.request_id);
        let chat = self
            .opened::<ConversationReorder>(caller, chat, &request)
            .await?;
        let moved = self.turns.reorder(chat, params.execution_ids).await;
        Ok(ConversationReorderResult {
            request_id: request,
            outcome: wire_outcome(moved.map_err(refused)?),
        })
    }
}

#[async_trait]
impl Handle<ConversationRemove> for RunningArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationRemoveParams,
    ) -> Changed<ConversationRemoveError> {
        let (chat, request) = (&params.conversation_id, params.request_id);
        let chat = self
            .opened::<ConversationRemove>(caller, chat, &request)
            .await?;
        let removed = self.turns.remove(chat, params.execution_id).await;
        changed(request, removed.map_err(refused)?)
    }
}

#[async_trait]
impl Handle<ConversationClose> for RunningArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationCloseParams,
    ) -> Changed<ConversationCloseError> {
        let (chat, request) = (&params.conversation_id, params.request_id);
        let chat = self
            .opened::<ConversationClose>(caller, chat, &request)
            .await?;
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
