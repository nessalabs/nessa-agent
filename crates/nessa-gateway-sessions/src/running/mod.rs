mod handlers;

pub(crate) use handlers::mode;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_agent_domain::agent_execution::executions::Initiation;
use nessa_contract_sessions::methods::{
    ReviewsRetry, SessionsClose, SessionsReorderTurns, SessionsResetSandbox, SessionsSetAgent,
    SessionsSetApprovalMode, SessionsSetModel, SessionsStartFresh, TurnsRemove,
};
use nessa_conversation::application::ConversationModelSelection;
use nessa_gateway_frame::Routes;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_session_view::view::{ConversationReorderOutcome, ConversationSandboxView};
use nessa_types::agents::AgentId;

use crate::door::{ChatDoor, Opened};
use crate::refusals::NotRun;
use crate::standings::Standings;

#[async_trait]
pub trait HowItRuns: Send + Sync {
    async fn set_model(
        &self,
        chat: Opened,
        only_on: Option<AgentId>,
        model: ConversationModelId,
    ) -> Result<ConversationModelSelection, NotRun>;

    async fn switch_agent(
        &self,
        chat: Opened,
        agent: AgentId,
        model: ConversationModelId,
    ) -> Result<Option<ConversationApprovalMode>, NotRun>;

    async fn set_approval_mode(
        &self,
        chat: Opened,
        mode: ConversationApprovalMode,
    ) -> Result<ConversationApprovalMode, NotRun>;

    async fn start_fresh(&self, chat: Opened) -> Result<bool, NotRun>;

    async fn reset_sandbox(
        &self,
        chat: Opened,
        expected_lease: Option<u64>,
    ) -> Result<ConversationSandboxView, NotRun>;
}

#[async_trait]
pub trait WaitingTurns: Send + Sync {
    async fn reorder(
        &self,
        chat: Opened,
        turns: Vec<String>,
    ) -> Result<ConversationReorderOutcome, NotRun>;

    async fn ask_again(&self, by: Pressed, turn: String) -> Result<(), NotRun>;

    async fn remove(&self, chat: Opened, turn: String) -> Result<bool, NotRun>;

    async fn close(&self, chat: Opened) -> Result<(), NotRun>;
}

#[derive(Clone, Debug)]
pub struct Pressed {
    pub chat: Opened,
    pub started: Initiation,
    pub offers_remember: bool,
}

pub struct RunningArea {
    pub door: Arc<dyn ChatDoor>,
    pub runs: Arc<dyn HowItRuns>,
    pub turns: Arc<dyn WaitingTurns>,
    pub standings: Standings,
}

impl RunningArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<SessionsSetModel, _>(&area)
            .on::<SessionsSetAgent, _>(&area)
            .on::<SessionsSetApprovalMode, _>(&area)
            .on::<SessionsStartFresh, _>(&area)
            .on::<SessionsResetSandbox, _>(&area)
            .on::<SessionsReorderTurns, _>(&area)
            .on::<ReviewsRetry, _>(&area)
            .on::<TurnsRemove, _>(&area)
            .on::<SessionsClose, _>(&area)
    }
}
