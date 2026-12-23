mod handlers;
mod refusals;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_agent_ports::agent_execution::permissions::PermissionSelectionState;
use nessa_conversation::application::ConversationModelSelection;
use nessa_gateway_frame::Routes;
use nessa_product_values::Applied;
use nessa_protocol::product::methods::{
    ConversationClose, ConversationRemove, ConversationReorder, ConversationResetSandbox,
    ConversationSetApprovalMode, ConversationSetModel, ConversationStartFresh,
    ConversationSwitchAgent,
};
use nessa_protocol::product_contract::generated::ConversationErrorCode;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_session_view::view::{
    ConversationAgentExit, ConversationReorderOutcome, ConversationSandboxView,
};
use nessa_types::agents::AgentId;

use crate::door::{ChatDoor, Opened};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Beside {
    AgentExit(ConversationAgentExit),
    SelectionNotApplied,
    Permission(PermissionSelectionState),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotRun {
    pub code: ConversationErrorCode,
    pub applied: Applied,
    pub beside: Option<Beside>,
}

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

    async fn remove(&self, chat: Opened, turn: String) -> Result<bool, NotRun>;

    async fn close(&self, chat: Opened) -> Result<(), NotRun>;
}

pub struct RunningArea {
    pub door: Arc<dyn ChatDoor>,
    pub runs: Arc<dyn HowItRuns>,
    pub turns: Arc<dyn WaitingTurns>,
}

impl RunningArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<ConversationSetModel, _>(&area)
            .on::<ConversationSwitchAgent, _>(&area)
            .on::<ConversationSetApprovalMode, _>(&area)
            .on::<ConversationStartFresh, _>(&area)
            .on::<ConversationResetSandbox, _>(&area)
            .on::<ConversationReorder, _>(&area)
            .on::<ConversationRemove, _>(&area)
            .on::<ConversationClose, _>(&area)
    }
}
