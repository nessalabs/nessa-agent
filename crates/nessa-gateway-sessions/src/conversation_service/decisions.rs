use async_trait::async_trait;
use nessa_conversation::application::{
    ConversationCaller, DecisionExplainOutcome, DecisionLogPageResult, DecisionOverview,
    DecisionsRead, HelperSettingsChange, StoredHelperQueue, StoredHelperSettings,
};
use nessa_protocol::product::generated::ProductMethod;
use nessa_session_view::domain::ConversationId;
use nessa_session_view::view::OwnerAsk;

use super::{not_changed, not_read, ServiceDecisions};
use crate::decisions::{ChatDecisions, DecisionHelper, DecisionHistory, Explanation, LogPage};
use crate::door::Opened;
use crate::failed::Failed;

#[async_trait]
impl ChatDecisions for ServiceDecisions {
    async fn asked_in(&self, chat: Opened) -> Result<DecisionsRead, Failed> {
        self.0
            .decisions(chat.chat, chat.acting)
            .await
            .map_err(not_read(ProductMethod::ConversationDecisions))
    }

    async fn pause_pick(&self, chat: Opened, ask: &str, paused: bool) -> Result<bool, Failed> {
        self.0
            .pause_auto_pick(chat.chat, chat.acting, ask, paused)
            .await
            .map_err(not_changed(ProductMethod::ConversationPauseAutoPick))
    }
}

#[async_trait]
impl DecisionHistory for ServiceDecisions {
    async fn log(
        &self,
        by: ConversationCaller,
        page: LogPage,
    ) -> Result<DecisionLogPageResult, Failed> {
        self.0
            .decision_log(by, page.project, page.cursor, page.limit)
            .await
            .map_err(not_read(ProductMethod::DecisionLog))
    }

    async fn overview(
        &self,
        by: ConversationCaller,
        project: Option<String>,
    ) -> Result<DecisionOverview, Failed> {
        self.0
            .decision_overview(by, project)
            .await
            .map_err(not_read(ProductMethod::DecisionOverview))
    }

    async fn explain(
        &self,
        by: ConversationCaller,
        why: Explanation,
    ) -> Result<DecisionExplainOutcome, Failed> {
        self.0
            .explain_decision(by, why.chat, why.ask, why.reason)
            .await
            .map_err(not_changed(ProductMethod::DecisionExplain))
    }
}

#[async_trait]
impl DecisionHelper for ServiceDecisions {
    async fn settings(
        &self,
        by: ConversationCaller,
        project: Option<String>,
    ) -> Result<StoredHelperSettings, Failed> {
        self.0
            .helper_settings(by, project)
            .await
            .map_err(not_read(ProductMethod::DecisionHelperSettings))
    }

    async fn set(
        &self,
        by: ConversationCaller,
        project: Option<String>,
        change: HelperSettingsChange,
        base_rev: u64,
    ) -> Result<StoredHelperSettings, Failed> {
        self.0
            .set_helper_settings(by, project, change, base_rev)
            .await
            .map_err(not_changed(ProductMethod::DecisionSetHelper))
    }

    async fn queue(
        &self,
        by: ConversationCaller,
        project: Option<String>,
    ) -> Result<StoredHelperQueue, Failed> {
        self.0
            .helper_queue(by, project)
            .await
            .map_err(not_read(ProductMethod::DecisionHelperQueue))
    }

    async fn show_anyway(
        &self,
        by: ConversationCaller,
        chat: ConversationId,
        ask: String,
    ) -> Result<OwnerAsk, Failed> {
        self.0
            .show_decision_anyway(by, chat, ask)
            .await
            .map_err(not_changed(ProductMethod::DecisionShowAnyway))
    }

    async fn forget_note(&self, by: ConversationCaller, note: String) -> Result<bool, Failed> {
        self.0
            .forget_helper_note(by, note)
            .await
            .map_err(not_changed(ProductMethod::DecisionForgetNote))
    }
}
