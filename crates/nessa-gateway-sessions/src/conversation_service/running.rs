use async_trait::async_trait;
use nessa_contract_sessions::methods::names;
use nessa_conversation::application::{
    ConversationError, ConversationModelSelection, ConversationService,
};
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_session_view::view::{ConversationReorderOutcome, ConversationSandboxView};
use nessa_types::agents::AgentId;

use super::not_run;
use crate::door::Opened;
use crate::refusals::NotRun;
use crate::running::{HowItRuns, Pressed, WaitingTurns};

pub struct ServiceRunning(pub ConversationService);

#[async_trait]
impl HowItRuns for ServiceRunning {
    async fn set_model(
        &self,
        chat: Opened,
        only_on: Option<AgentId>,
        model: ConversationModelId,
    ) -> Result<ConversationModelSelection, NotRun> {
        self.0
            .set_model(chat.chat, chat.acting, only_on, model)
            .await
            .map_err(not_run(names::SESSIONS_SET_MODEL))
    }

    async fn switch_agent(
        &self,
        chat: Opened,
        agent: AgentId,
        model: ConversationModelId,
    ) -> Result<Option<ConversationApprovalMode>, NotRun> {
        self.0
            .switch_agent(chat.chat, chat.acting, agent, model)
            .await
            .map_err(not_run(names::SESSIONS_SET_AGENT))
    }

    async fn set_approval_mode(
        &self,
        chat: Opened,
        mode: ConversationApprovalMode,
    ) -> Result<ConversationApprovalMode, NotRun> {
        self.0
            .set_approval_mode(chat.chat, chat.acting, mode)
            .await
            .map_err(not_run(names::SESSIONS_SET_APPROVAL_MODE))
    }

    async fn start_fresh(&self, chat: Opened) -> Result<bool, NotRun> {
        self.0
            .start_fresh(chat.chat, chat.acting)
            .await
            .map_err(not_run(names::SESSIONS_START_FRESH))
    }

    async fn reset_sandbox(
        &self,
        chat: Opened,
        expected_lease: Option<u64>,
    ) -> Result<ConversationSandboxView, NotRun> {
        self.0
            .reset_sandbox(chat.chat, chat.acting, expected_lease)
            .await
            .and_then(|sandbox| sandbox.ok_or(ConversationError::Unavailable))
            .map_err(not_run(names::SESSIONS_RESET_SANDBOX))
    }
}

#[async_trait]
impl WaitingTurns for ServiceRunning {
    async fn reorder(
        &self,
        chat: Opened,
        turns: Vec<String>,
    ) -> Result<ConversationReorderOutcome, NotRun> {
        self.0
            .reorder(chat.chat, chat.acting, turns)
            .await
            .map_err(not_run(names::SESSIONS_REORDER_TURNS))
    }

    async fn ask_again(&self, by: Pressed, turn: String) -> Result<(), NotRun> {
        self.0
            .ask_again(
                by.chat.chat,
                by.chat.acting,
                by.started,
                by.offers_remember,
                turn,
            )
            .await
            .map_err(not_run(names::REVIEWS_RETRY))
    }

    async fn remove(&self, chat: Opened, turn: String) -> Result<bool, NotRun> {
        self.0
            .remove(chat.chat, chat.acting, turn)
            .await
            .map_err(not_run(names::TURNS_REMOVE))
    }

    async fn close(&self, chat: Opened) -> Result<(), NotRun> {
        self.0
            .close(chat.chat, chat.acting)
            .await
            .map_err(not_run(names::SESSIONS_CLOSE))
    }
}
