use async_trait::async_trait;
use nessa_artifacts::application::ChatArtifacts;
use nessa_conversation::application::{ConversationError, ConversationService};
use nessa_product_values::{Applied, Method};
use nessa_protocol::conversation::domain::ConversationTitle;
use nessa_protocol::product::methods::{
    ConversationArchive, ConversationDelete, ConversationRename, ConversationUnarchive,
};

use super::told;
use crate::door::Opened;
use crate::upkeep::{ChatUpkeep, Failed};

pub struct ServiceUpkeep(pub ConversationService);

fn failed(method: &'static str, error: &ConversationError, refused_before_writing: bool) -> Failed {
    Failed {
        code: told(method, error),
        applied: if refused_before_writing {
            Applied::No
        } else {
            Applied::Unknown
        },
    }
}

fn summary_unchanged(method: &'static str, error: ConversationError) -> Failed {
    let before = matches!(
        error,
        ConversationError::InvalidInput | ConversationError::NotFound | ConversationError::Deleted
    );
    failed(method, &error, before)
}

fn not_deleted(error: ConversationError) -> Failed {
    let method = ConversationDelete::NAME;
    let before = matches!(
        error,
        ConversationError::NotFound | ConversationError::IdempotencyConflict
    );
    failed(method, &error, before)
}

#[async_trait]
impl ChatUpkeep for ServiceUpkeep {
    async fn rename(&self, chat: Opened, title: ConversationTitle) -> Result<bool, Failed> {
        self.0
            .rename(chat.chat, chat.acting, title)
            .await
            .map_err(|error| summary_unchanged(ConversationRename::NAME, error))
    }

    async fn archive(&self, chat: Opened, archived: bool) -> Result<bool, Failed> {
        let method = if archived {
            ConversationArchive::NAME
        } else {
            ConversationUnarchive::NAME
        };
        self.0
            .archive(chat.chat, chat.acting, archived)
            .await
            .map_err(|error| summary_unchanged(method, error))
    }

    async fn delete(&self, chat: Opened, artifacts: ChatArtifacts) -> Result<bool, Failed> {
        chat.acting
            .actor()
            .map_err(|error| failed(ConversationDelete::NAME, &error, true))?;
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
