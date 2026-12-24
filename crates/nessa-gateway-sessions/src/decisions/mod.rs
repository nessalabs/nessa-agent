pub(crate) mod answers;
mod fit;
mod handlers;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_conversation::application::{
    ConversationCaller, DecisionExplainOutcome, DecisionLogPageResult, DecisionOverview,
    DecisionsRead, HelperSettingsChange, StoredHelperQueue, StoredHelperSettings,
};
use nessa_gateway_frame::Routes;

use nessa_session_view::domain::ConversationId;
use nessa_session_view::view::OwnerAsk;

use crate::door::{ChatDoor, Opened};
use crate::failed::Failed;

#[async_trait]
pub trait ChatDecisions: Send + Sync {
    async fn asked_in(&self, chat: Opened) -> Result<DecisionsRead, Failed>;

    async fn pause_pick(&self, chat: Opened, ask: &str, paused: bool) -> Result<bool, Failed>;
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LogPage {
    pub project: Option<String>,
    pub cursor: Option<String>,
    pub limit: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Explanation {
    pub chat: Option<ConversationId>,
    pub ask: String,
    pub reason: String,
}

#[async_trait]
pub trait DecisionHistory: Send + Sync {
    async fn log(
        &self,
        by: ConversationCaller,
        page: LogPage,
    ) -> Result<DecisionLogPageResult, Failed>;

    async fn overview(
        &self,
        by: ConversationCaller,
        project: Option<String>,
    ) -> Result<DecisionOverview, Failed>;

    async fn explain(
        &self,
        by: ConversationCaller,
        why: Explanation,
    ) -> Result<DecisionExplainOutcome, Failed>;
}

#[async_trait]
pub trait DecisionHelper: Send + Sync {
    async fn settings(
        &self,
        by: ConversationCaller,
        project: Option<String>,
    ) -> Result<StoredHelperSettings, Failed>;

    async fn set(
        &self,
        by: ConversationCaller,
        project: Option<String>,
        change: HelperSettingsChange,
        base_rev: u64,
    ) -> Result<StoredHelperSettings, Failed>;

    async fn queue(
        &self,
        by: ConversationCaller,
        project: Option<String>,
    ) -> Result<StoredHelperQueue, Failed>;

    async fn show_anyway(
        &self,
        by: ConversationCaller,
        chat: ConversationId,
        ask: String,
    ) -> Result<OwnerAsk, Failed>;

    async fn forget_note(&self, by: ConversationCaller, note: String) -> Result<bool, Failed>;
}

pub struct DecisionsArea {
    pub door: Arc<dyn ChatDoor>,
    pub chats: Arc<dyn ChatDecisions>,
    pub history: Arc<dyn DecisionHistory>,
    pub helper: Arc<dyn DecisionHelper>,
}

impl DecisionsArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<nessa_contract_sessions::methods::SessionsListDecisions, _>(&area)
            .on::<nessa_contract_sessions::methods::DecisionsSetAutoPick, _>(&area)
            .on::<nessa_contract_sessions::methods::DecisionsListSettled, _>(&area)
            .on::<nessa_contract_sessions::methods::DecisionsGetOverview, _>(&area)
            .on::<nessa_contract_sessions::methods::DecisionsExplain, _>(&area)
            .on::<nessa_contract_sessions::methods::DecisionsGetHelper, _>(&area)
            .on::<nessa_contract_sessions::methods::DecisionsSetHelper, _>(&area)
            .on::<nessa_contract_sessions::methods::DecisionsGetHelperQueue, _>(&area)
            .on::<nessa_contract_sessions::methods::DecisionsShowAnyway, _>(&area)
            .on::<nessa_contract_sessions::methods::DecisionsDeleteHelperNote, _>(&area)
    }
}
