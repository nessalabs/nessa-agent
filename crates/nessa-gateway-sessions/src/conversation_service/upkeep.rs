use async_trait::async_trait;
use nessa_artifacts::application::ChatArtifacts;
use nessa_contract_sessions::methods::names;
use nessa_conversation::application::ConversationService;
use nessa_conversation::refused_command::ChatCommand;
use nessa_session_view::domain::ConversationTitle;

use super::{not_changed, not_read};
use crate::door::Opened;
use crate::failed::Failed;
use crate::upkeep::ChatUpkeep;

pub struct ServiceUpkeep(pub ConversationService);

#[async_trait]
impl ChatUpkeep for ServiceUpkeep {
    async fn rename(&self, chat: Opened, title: ConversationTitle) -> Result<bool, Failed> {
        self.0
            .rename(chat.chat, chat.acting, title)
            .await
            .map_err(not_changed(names::CONVERSATION_RENAME, ChatCommand::Other))
    }

    async fn archive(&self, chat: Opened, archived: bool) -> Result<bool, Failed> {
        let method = if archived {
            names::CONVERSATION_ARCHIVE
        } else {
            names::CONVERSATION_UNARCHIVE
        };
        self.0
            .archive(chat.chat, chat.acting, archived)
            .await
            .map_err(not_changed(method, ChatCommand::Other))
    }

    async fn delete(&self, chat: Opened, artifacts: ChatArtifacts) -> Result<bool, Failed> {
        let actor = chat.acting.actor();
        actor.map_err(not_read(names::CONVERSATION_DELETE))?;
        self.0
            .delete_with(chat.chat, chat.acting, artifacts)
            .await
            .map_err(not_changed(names::CONVERSATION_DELETE, ChatCommand::Delete))
    }
}

#[cfg(test)]
mod tests {
    use nessa_conversation::application::ConversationError;
    use nessa_product_values::Applied;

    use super::*;

    #[test]
    fn spec_sessarea_003_late_bad_request() {
        let refused =
            |error| not_changed(names::CONVERSATION_DELETE, ChatCommand::Delete)(error).applied;
        assert_eq!(refused(ConversationError::InvalidInput), Applied::Unknown);
        assert_eq!(refused(ConversationError::NotFound), Applied::No);
    }
}
