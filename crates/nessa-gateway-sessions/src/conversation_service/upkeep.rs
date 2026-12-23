use async_trait::async_trait;
use nessa_artifacts::application::ChatArtifacts;
use nessa_conversation::application::{error_code, ConversationError, ConversationService};
use nessa_product_values::Applied;
use nessa_protocol::conversation::domain::ConversationTitle;

use crate::door::Opened;
use crate::upkeep::{ChatUpkeep, Failed};

pub struct ServiceUpkeep(pub ConversationService);

fn failed(error: &ConversationError, refused_before_writing: bool) -> Failed {
    Failed {
        code: error_code(error),
        applied: if refused_before_writing {
            Applied::No
        } else {
            Applied::Unknown
        },
    }
}

fn summary_unchanged(error: ConversationError) -> Failed {
    let before = matches!(
        error,
        ConversationError::InvalidInput | ConversationError::NotFound | ConversationError::Deleted
    );
    failed(&error, before)
}

fn not_deleted(error: ConversationError) -> Failed {
    let before = matches!(
        error,
        ConversationError::NotFound | ConversationError::IdempotencyConflict
    );
    failed(&error, before)
}

#[async_trait]
impl ChatUpkeep for ServiceUpkeep {
    async fn rename(&self, chat: Opened, title: ConversationTitle) -> Result<bool, Failed> {
        self.0
            .rename(chat.chat, chat.acting, title)
            .await
            .map_err(summary_unchanged)
    }

    async fn archive(&self, chat: Opened, archived: bool) -> Result<bool, Failed> {
        self.0
            .archive(chat.chat, chat.acting, archived)
            .await
            .map_err(summary_unchanged)
    }

    async fn delete(&self, chat: Opened, artifacts: ChatArtifacts) -> Result<bool, Failed> {
        chat.acting.actor().map_err(|error| failed(&error, true))?;
        self.0
            .delete_with(chat.chat, chat.acting, artifacts)
            .await
            .map_err(not_deleted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_sessarea_003_late_bad_request() {
        assert_eq!(
            not_deleted(ConversationError::InvalidInput).applied,
            Applied::Unknown
        );
        assert_eq!(
            not_deleted(ConversationError::NotFound).applied,
            Applied::No
        );
    }
}
