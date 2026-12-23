use async_trait::async_trait;
use nessa_contract_sessions::methods::names;
use nessa_conversation::application::{
    agent_exit, ConversationError, ConversationModelSelection, ConversationService,
};
use nessa_conversation::refused_command::{applied, ChatCommand};
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_session_view::view::{ConversationReorderOutcome, ConversationSandboxView};
use nessa_types::agents::AgentId;

use super::told;
use crate::door::Opened;
use crate::running::{Beside, HowItRuns, NotRun, WaitingTurns};

pub struct ServiceRunning(pub ConversationService);

fn beside(error: &ConversationError) -> Option<Beside> {
    match error.cause() {
        ConversationError::SelectionNotApplied { .. } => Some(Beside::SelectionNotApplied),
        ConversationError::PermissionAnswer { selection, .. } => {
            Some(Beside::Permission(*selection))
        }
        error => agent_exit(error).map(Beside::AgentExit),
    }
}

fn command(method: &str) -> ChatCommand {
    match method {
        names::CONVERSATION_SET_MODEL | names::CONVERSATION_SWITCH_AGENT => {
            ChatCommand::ChooseAgentOrModel
        }
        names::CONVERSATION_RESET_SANDBOX => ChatCommand::ResetSandbox,
        names::CONVERSATION_CLOSE => ChatCommand::Close,
        _ => ChatCommand::Other,
    }
}

fn not_run(method: &'static str) -> impl FnOnce(ConversationError) -> NotRun {
    move |error| NotRun {
        code: told(method, &error),
        applied: applied(command(method), &error),
        beside: beside(&error),
    }
}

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
            .map_err(not_run(names::CONVERSATION_SET_MODEL))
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
            .map_err(not_run(names::CONVERSATION_SWITCH_AGENT))
    }

    async fn set_approval_mode(
        &self,
        chat: Opened,
        mode: ConversationApprovalMode,
    ) -> Result<ConversationApprovalMode, NotRun> {
        self.0
            .set_approval_mode(chat.chat, chat.acting, mode)
            .await
            .map_err(not_run(names::CONVERSATION_SET_APPROVAL_MODE))
    }

    async fn start_fresh(&self, chat: Opened) -> Result<bool, NotRun> {
        self.0
            .start_fresh(chat.chat, chat.acting)
            .await
            .map_err(not_run(names::CONVERSATION_START_FRESH))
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
            .map_err(not_run(names::CONVERSATION_RESET_SANDBOX))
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
            .map_err(not_run(names::CONVERSATION_REORDER))
    }

    async fn remove(&self, chat: Opened, turn: String) -> Result<bool, NotRun> {
        self.0
            .remove(chat.chat, chat.acting, turn)
            .await
            .map_err(not_run(names::CONVERSATION_REMOVE))
    }

    async fn close(&self, chat: Opened) -> Result<(), NotRun> {
        self.0
            .close(chat.chat, chat.acting)
            .await
            .map_err(not_run(names::CONVERSATION_CLOSE))
    }
}

#[cfg(test)]
mod tests {
    use nessa_agent_ports::agent_execution::agents::AgentError;
    use nessa_product_values::shapes::ConversationErrorCode;
    use nessa_product_values::Applied;

    use super::*;

    fn certain(error: fn() -> ConversationError) -> Vec<&'static str> {
        [
            names::CONVERSATION_SET_MODEL,
            names::CONVERSATION_SWITCH_AGENT,
            names::CONVERSATION_SET_APPROVAL_MODE,
            names::CONVERSATION_START_FRESH,
            names::CONVERSATION_RESET_SANDBOX,
            names::CONVERSATION_REORDER,
            names::CONVERSATION_REMOVE,
            names::CONVERSATION_CLOSE,
        ]
        .into_iter()
        .filter(|method| not_run(method)(error()).applied == Applied::No)
        .collect()
    }

    #[test]
    fn spec_sessarea_016_each_way_to_run_a_chat_knows_what_it_refused() {
        assert_eq!(
            certain(|| ConversationError::SelectionNotApplied {
                code: ConversationErrorCode::TemporarilyUnavailable,
            }),
            [
                names::CONVERSATION_SET_MODEL,
                names::CONVERSATION_SWITCH_AGENT
            ]
        );
        assert_eq!(
            certain(|| ConversationError::RevisionChanged),
            [names::CONVERSATION_RESET_SANDBOX]
        );
        let gone = certain(|| ConversationError::Agent(AgentError::AgentUnavailable));
        assert_eq!(gone.len(), 7);
        assert!(!gone.contains(&names::CONVERSATION_CLOSE));
    }
}
