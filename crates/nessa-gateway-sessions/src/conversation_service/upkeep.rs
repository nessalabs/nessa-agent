use async_trait::async_trait;
use nessa_artifacts::application::ChatArtifacts;
use nessa_contract_sessions::methods::names;
use nessa_conversation::application::{ConversationError, ConversationService};
use nessa_conversation::refused_command::{applied, ChatCommand};
use nessa_product_values::Applied;
use nessa_session_view::domain::ConversationTitle;

use super::told;
use crate::door::Opened;
use crate::upkeep::{ChatUpkeep, Failed};

pub struct ServiceUpkeep(pub ConversationService);

fn failed(method: &'static str, command: ChatCommand, error: &ConversationError) -> Failed {
    Failed {
        code: told(method, error),
        applied: applied(command, error),
    }
}

#[async_trait]
impl ChatUpkeep for ServiceUpkeep {
    async fn rename(&self, chat: Opened, title: ConversationTitle) -> Result<bool, Failed> {
        self.0
            .rename(chat.chat, chat.acting, title)
            .await
            .map_err(|error| failed(names::CONVERSATION_RENAME, ChatCommand::Other, &error))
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
            .map_err(|error| failed(method, ChatCommand::Other, &error))
    }

    async fn delete(&self, chat: Opened, artifacts: ChatArtifacts) -> Result<bool, Failed> {
        chat.acting.actor().map_err(|error| Failed {
            code: told(names::CONVERSATION_DELETE, &error),
            applied: Applied::No,
        })?;
        self.0
            .delete_with(chat.chat, chat.acting, artifacts)
            .await
            .map_err(|error| failed(names::CONVERSATION_DELETE, ChatCommand::Delete, &error))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_sessarea_003_late_bad_request() {
        assert_eq!(
            failed(
                names::CONVERSATION_DELETE,
                ChatCommand::Delete,
                &ConversationError::InvalidInput
            )
            .applied,
            Applied::Unknown
        );
        assert_eq!(
            failed(
                names::CONVERSATION_DELETE,
                ChatCommand::Delete,
                &ConversationError::NotFound
            )
            .applied,
            Applied::No
        );
    }
}
