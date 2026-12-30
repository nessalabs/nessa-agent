use async_trait::async_trait;
use nessa_contract_sessions::methods::names;
use nessa_conversation::application::{
    error_code, refusal_causes, ConversationCaller, ConversationError, ConversationService,
    SetupChange, SetupOutcome, WorkChange, WorkOutcome, WorkStanding,
};
use nessa_conversation::domain::ChatSetup;
use nessa_conversation::refused_command::{applied, ChatCommand};
use nessa_product_values::shapes::SessionErrorCode;
use nessa_product_values::Applied;
use nessa_session_view::domain::ConversationId;

use crate::{ChatWork, Failed};

pub struct ServiceChatWork(pub Option<ConversationService>);

impl ServiceChatWork {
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
        "conversation command refusal causes",
    );
    Failed { code, applied }
}

#[async_trait]
impl ChatWork for ServiceChatWork {
    async fn standing(
        &self,
        chat: ConversationId,
        by: ConversationCaller,
    ) -> Result<Option<WorkStanding>, Failed> {
        let work = self.service()?.work(&chat, &by).await;
        work.map_err(|error| failed(names::SESSIONS_GET_WORK, &error, Applied::No))
    }

    async fn change(
        &self,
        chat: ConversationId,
        by: ConversationCaller,
        change: WorkChange,
    ) -> Result<WorkOutcome, Failed> {
        let method = match change {
            WorkChange::Add => names::SESSIONS_ADD_WORK,
            WorkChange::Undo => names::SESSIONS_UNDO_WORK,
        };
        let changed = self.service()?.change_work(chat, by, change).await;
        changed.map_err(|error| failed(method, &error, applied(ChatCommand::Other, &error)))
    }

    async fn setup(
        &self,
        chat: ConversationId,
        by: ConversationCaller,
    ) -> Result<Option<ChatSetup>, Failed> {
        let setup = self.service()?.setup(&chat, &by).await;
        setup.map_err(|error| failed(names::SESSIONS_GET_SETUP, &error, Applied::No))
    }

    async fn change_setup(
        &self,
        chat: ConversationId,
        by: ConversationCaller,
        step: SetupChange,
    ) -> Result<SetupOutcome, Failed> {
        let method = match &step {
            SetupChange::Answer { .. } => names::SESSIONS_ANSWER_SETUP,
            SetupChange::TryAgain => names::SESSIONS_RETRY_SETUP,
            SetupChange::Close => names::SESSIONS_CLOSE_SETUP,
        };
        let changed = self.service()?.change_setup(chat, by, step).await;
        changed.map_err(|error| failed(method, &error, applied(ChatCommand::Other, &error)))
    }
}
