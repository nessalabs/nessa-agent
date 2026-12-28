use async_trait::async_trait;
use nessa_contract_sessions::methods::names;
use nessa_conversation::application::{
    CompanionError, CompanionKey, ConversationService, PlacedCompanion,
};
use nessa_conversation::refused_command::ChatCommand;

use super::not_changed;
use crate::companions::{ChatCompanions, CompanionFailed};
use crate::door::Opened;

pub struct ServiceCompanions(pub ConversationService);

fn failed(method: &'static str) -> impl FnOnce(CompanionError) -> CompanionFailed {
    move |error| match error {
        CompanionError::NotAllowed => CompanionFailed::NotAllowed,
        CompanionError::Chat(error) => {
            CompanionFailed::Chat(not_changed(method, ChatCommand::Other)(error))
        }
    }
}

#[async_trait]
impl ChatCompanions for ServiceCompanions {
    async fn set(&self, chat: Opened, placed: PlacedCompanion) -> Result<bool, CompanionFailed> {
        self.0
            .set_companion(chat.chat, chat.acting, placed)
            .await
            .map_err(failed(names::SESSIONS_SET_COMPANION))
    }

    async fn remove(
        &self,
        chat: Opened,
        key: CompanionKey,
        at: Option<String>,
    ) -> Result<bool, CompanionFailed> {
        self.0
            .remove_companion(chat.chat, chat.acting, key, at)
            .await
            .map_err(failed(names::SESSIONS_REMOVE_COMPANION))
    }
}
