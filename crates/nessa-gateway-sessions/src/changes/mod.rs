mod handlers;

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use nessa_agent_domain::agent_execution::executions::ExecutionId;
use nessa_changes::application::{FileAnswer, FileRequest, StoredGuide};
use nessa_changes::domain::{ChangeVersion, KeptTurn, PullName};
use nessa_conversation::application::{ChangesFailure, ConversationCaller, ConversationChanges};
use nessa_gateway_frame::Routes;
use nessa_product_values::Applied;

use nessa_session_view::domain::ConversationId;
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangesRefused {
    pub why: ChangesFailure,
    pub applied: Applied,
}

#[async_trait]
pub trait ChatChanges: Send + Sync {
    async fn read(
        &self,
        by: &ConversationCaller,
        chat: &ConversationId,
        kept_version: Option<&str>,
    ) -> Result<ConversationChanges, ChangesRefused>;

    async fn turn(
        &self,
        by: &ConversationCaller,
        chat: &ConversationId,
        turn: &ExecutionId,
    ) -> Result<ConversationChanges, ChangesRefused>;

    async fn turns(
        &self,
        by: &ConversationCaller,
        chat: &ConversationId,
    ) -> Result<Vec<KeptTurn>, ChangesRefused>;

    async fn file(
        &self,
        by: &ConversationCaller,
        chat: &ConversationId,
        asked: FileRequest,
    ) -> Result<FileAnswer, ChangesRefused>;

    async fn guide(
        &self,
        by: &ConversationCaller,
        chat: &ConversationId,
    ) -> Result<Option<(PathBuf, Option<StoredGuide>)>, ChangesRefused>;

    async fn set_guide(
        &self,
        by: &ConversationCaller,
        chat: &ConversationId,
        version: &str,
        guide: Value,
    ) -> Result<(PathBuf, ChangeVersion), ChangesRefused>;

    async fn pull_guide(&self, pull: &PullName) -> Result<Option<StoredGuide>, ChangesRefused>;
}

pub struct ChangesArea {
    pub changes: Arc<dyn ChatChanges>,
}

impl ChangesArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<nessa_contract_sessions::methods::ChangesList, _>(&area)
            .on::<nessa_contract_sessions::methods::ChangesListTurns, _>(&area)
            .on::<nessa_contract_sessions::methods::ChangesReadFile, _>(&area)
            .on::<nessa_contract_sessions::methods::ChangesGetGuide, _>(&area)
            .on::<nessa_contract_sessions::methods::PullGuidesGet, _>(&area)
            .on::<nessa_contract_sessions::methods::ChangesSetGuide, _>(&area)
    }
}
