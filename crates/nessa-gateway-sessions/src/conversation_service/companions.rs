use async_trait::async_trait;
use nessa_contract_sessions::methods::names;
use nessa_conversation::application::{Companion, CompanionKey, ConversationService};
use nessa_conversation::refused_command::ChatCommand;

use super::not_changed;
use crate::companions::ChatCompanions;
use crate::door::Opened;
use crate::failed::Failed;

pub struct ServiceCompanions(pub ConversationService);

#[async_trait]
impl ChatCompanions for ServiceCompanions {
    async fn set(&self, chat: Opened, companion: Companion) -> Result<bool, Failed> {
        self.0
            .set_companion(chat.chat, chat.acting, companion)
            .await
            .map_err(not_changed(
                names::SESSIONS_SET_COMPANION,
                ChatCommand::Other,
            ))
    }

    async fn remove(&self, chat: Opened, key: CompanionKey) -> Result<bool, Failed> {
        self.0
            .remove_companion(chat.chat, chat.acting, key)
            .await
            .map_err(not_changed(
                names::SESSIONS_REMOVE_COMPANION,
                ChatCommand::Other,
            ))
    }
}
