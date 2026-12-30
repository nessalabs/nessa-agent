use async_trait::async_trait;
use nessa_contract_sessions::methods::names;
use nessa_conversation::application::{ConversationService, WorkChange, WorkOutcome, WorkStanding};
use nessa_conversation::refused_command::ChatCommand;

use super::{not_changed, not_read};
use crate::chat_work::ChatWork;
use crate::door::Opened;
use crate::failed::Failed;

pub struct ServiceChatWork(pub ConversationService);

#[async_trait]
impl ChatWork for ServiceChatWork {
    async fn standing(&self, chat: Opened) -> Result<Option<WorkStanding>, Failed> {
        self.0
            .work(&chat.chat, &chat.acting)
            .await
            .map_err(not_read(names::SESSIONS_GET_WORK))
    }

    async fn change(&self, chat: Opened, change: WorkChange) -> Result<WorkOutcome, Failed> {
        let method = match change {
            WorkChange::Add => names::SESSIONS_ADD_WORK,
            WorkChange::Undo => names::SESSIONS_UNDO_WORK,
        };
        self.0
            .change_work(chat.chat, chat.acting, change)
            .await
            .map_err(not_changed(method, ChatCommand::Other))
    }
}
