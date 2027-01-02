use std::path::PathBuf;

use async_trait::async_trait;
use nessa_agent_domain::agent_execution::executions::ExecutionId;
use nessa_changes::application::{ChangesError, FileAnswer, FileRequest, StoredGuide};
use nessa_changes::domain::{ChangeVersion, KeptTurn, PullName};
use nessa_conversation::application::{
    ChangesFailure, ConversationCaller, ConversationChanges, ConversationService,
};
use nessa_product_values::Applied;
use nessa_session_view::domain::ConversationId;
use serde_json::Value;

use crate::changes::{ChangesRefused, ChatChanges};

pub struct ServiceChanges(pub ConversationService);

fn not_read(why: ChangesFailure) -> ChangesRefused {
    ChangesRefused {
        why,
        applied: Applied::No,
    }
}

fn not_set(why: ChangesFailure) -> ChangesRefused {
    let applied = match &why {
        ChangesFailure::Unavailable
        | ChangesFailure::NotFound
        | ChangesFailure::Changes(ChangesError::StoreUnavailable) => Applied::Unknown,
        ChangesFailure::Changes(_) => Applied::No,
    };
    ChangesRefused { why, applied }
}

#[async_trait]
impl ChatChanges for ServiceChanges {
    async fn read(
        &self,
        by: &ConversationCaller,
        chat: &ConversationId,
        kept_version: Option<&str>,
    ) -> Result<ConversationChanges, ChangesRefused> {
        let read = self.0.read_changes(by, chat, kept_version).await;
        read.map_err(not_read)
    }

    async fn turn(
        &self,
        by: &ConversationCaller,
        chat: &ConversationId,
        turn: &ExecutionId,
    ) -> Result<ConversationChanges, ChangesRefused> {
        let read = self.0.read_turn_changes(by, chat, turn).await;
        read.map_err(not_read)
    }

    async fn turns(
        &self,
        by: &ConversationCaller,
        chat: &ConversationId,
    ) -> Result<Vec<KeptTurn>, ChangesRefused> {
        let read = self.0.list_kept_turns(by, chat).await;
        read.map_err(not_read)
    }

    async fn file(
        &self,
        by: &ConversationCaller,
        chat: &ConversationId,
        asked: FileRequest,
    ) -> Result<FileAnswer, ChangesRefused> {
        let read = self.0.read_change_file(by, chat, asked).await;
        read.map_err(not_read)
    }

    async fn guide(
        &self,
        by: &ConversationCaller,
        chat: &ConversationId,
    ) -> Result<Option<(PathBuf, Option<StoredGuide>)>, ChangesRefused> {
        let read = self.0.read_change_guide(by, chat).await;
        read.map_err(not_read)
    }

    async fn set_guide(
        &self,
        by: &ConversationCaller,
        chat: &ConversationId,
        version: &str,
        guide: Value,
    ) -> Result<(PathBuf, ChangeVersion), ChangesRefused> {
        let set = self.0.set_change_guide(by, chat, version, guide).await;
        set.map_err(not_set)
    }
    async fn pull_guide(&self, pull: &PullName) -> Result<Option<StoredGuide>, ChangesRefused> {
        self.0.pull_guide(pull).await.map_err(not_read)
    }
}
