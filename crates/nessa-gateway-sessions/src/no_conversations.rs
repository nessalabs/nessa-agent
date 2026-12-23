use async_trait::async_trait;
use nessa_artifacts::application::ChatArtifacts;
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_conversation::application::{
    ConversationCaller, ConversationError, ConversationModelSelection, DecisionExplainOutcome,
    DecisionForCall, DecisionLogPageResult, DecisionOverview, DecisionsRead, HelperSettingsChange,
    ListedPermissionRule, ProjectRulesRead, RuleChangeOutcome, RuleChangeRequest, RulePrincipal,
    StoredHelperQueue, StoredHelperSettings, VoiceRead, VoiceReadAnswer,
};
use nessa_conversation::domain::{ChannelId, ReplyStyle, ReplyStyleSettings, StyleRole};
use nessa_product_values::Applied;
use nessa_protocol::product_contract::generated::ConversationErrorCode;
use nessa_session_view::domain::{
    ConversationApprovalMode, ConversationId, ConversationModelId, ConversationTitle,
};
use nessa_session_view::view::{ConversationReorderOutcome, ConversationSandboxView, OwnerAsk};
use nessa_types::agents::AgentId;

use crate::decisions::{ChatDecisions, DecisionHelper, DecisionHistory, Explanation, LogPage};
use crate::door::Opened;
use crate::failed::Failed;
use crate::permission_rules::{KeptRules, RulesFailed};
use crate::project_rules::{RulesAsked, RulesOfProjects};
use crate::reply_styles::{ReplyStyleChoices, StylesFailed};
use crate::running::{HowItRuns, NotRun, WaitingTurns};
use crate::upkeep::ChatUpkeep;
use crate::voice::application::AutoPickPause;
use crate::voice::{DecisionsUnread, WaitingDecisions};

pub struct NoConversations;

const NOT_CONFIGURED: Failed = Failed {
    code: ConversationErrorCode::ConversationsNotConfigured,
    applied: Applied::No,
};

#[async_trait]
impl ChatUpkeep for NoConversations {
    async fn rename(&self, _: Opened, _: ConversationTitle) -> Result<bool, Failed> {
        Err(NOT_CONFIGURED)
    }

    async fn archive(&self, _: Opened, _: bool) -> Result<bool, Failed> {
        Err(NOT_CONFIGURED)
    }

    async fn delete(&self, _: Opened, _: ChatArtifacts) -> Result<bool, Failed> {
        Err(NOT_CONFIGURED)
    }
}

#[async_trait]
impl ReplyStyleChoices for NoConversations {
    async fn read(
        &self,
        _: ConversationCaller,
        _: Option<ChannelId>,
    ) -> Result<ReplyStyleSettings, StylesFailed> {
        Err(StylesFailed::NotConfigured)
    }

    async fn choose(
        &self,
        _: ConversationCaller,
        _: Option<ChannelId>,
        _: StyleRole,
        _: Option<ReplyStyle>,
    ) -> Result<ReplyStyleSettings, StylesFailed> {
        Err(StylesFailed::NotConfigured)
    }
}

impl KeptRules for NoConversations {
    fn list(&self, _: RulePrincipal) -> Result<Vec<ListedPermissionRule>, RulesFailed> {
        Err(RulesFailed::NotConfigured)
    }

    fn revoke(
        &self,
        _: &str,
        _: RulePrincipal,
        _: &ConversationCaller,
    ) -> Result<bool, RulesFailed> {
        Err(RulesFailed::NotConfigured)
    }
}

#[async_trait]
impl WaitingDecisions for NoConversations {
    async fn waiting(
        &self,
        _: &ConversationCaller,
    ) -> Result<Vec<DecisionForCall>, DecisionsUnread> {
        Err(DecisionsUnread::NotConfigured)
    }

    async fn chat_of(
        &self,
        _: &ConversationCaller,
        _: &str,
    ) -> Result<ConversationId, DecisionsUnread> {
        Err(DecisionsUnread::NotConfigured)
    }

    async fn read(
        &self,
        _: &ConversationCaller,
        _: &ConversationId,
        _: &str,
        _: VoiceRead,
    ) -> Result<VoiceReadAnswer, DecisionsUnread> {
        Err(DecisionsUnread::NotConfigured)
    }
}

#[async_trait]
impl AutoPickPause for NoConversations {
    async fn began(&self, _: &OrganizationId, _: &PrincipalId) {}

    async fn ended(
        &self,
        _: &OrganizationId,
        _: &PrincipalId,
        _: u64,
    ) -> Result<(), ConversationError> {
        Ok(())
    }
}

#[async_trait]
impl ChatDecisions for NoConversations {
    async fn asked_in(&self, _: Opened) -> Result<DecisionsRead, Failed> {
        Err(NOT_CONFIGURED)
    }

    async fn pause_pick(&self, _: Opened, _: &str, _: bool) -> Result<bool, Failed> {
        Err(NOT_CONFIGURED)
    }
}

#[async_trait]
impl DecisionHistory for NoConversations {
    async fn log(
        &self,
        _: ConversationCaller,
        _: LogPage,
    ) -> Result<DecisionLogPageResult, Failed> {
        Err(NOT_CONFIGURED)
    }

    async fn overview(
        &self,
        _: ConversationCaller,
        _: Option<String>,
    ) -> Result<DecisionOverview, Failed> {
        Err(NOT_CONFIGURED)
    }

    async fn explain(
        &self,
        _: ConversationCaller,
        _: Explanation,
    ) -> Result<DecisionExplainOutcome, Failed> {
        Err(NOT_CONFIGURED)
    }
}

#[async_trait]
impl DecisionHelper for NoConversations {
    async fn settings(
        &self,
        _: ConversationCaller,
        _: Option<String>,
    ) -> Result<StoredHelperSettings, Failed> {
        Err(NOT_CONFIGURED)
    }

    async fn set(
        &self,
        _: ConversationCaller,
        _: Option<String>,
        _: HelperSettingsChange,
        _: u64,
    ) -> Result<StoredHelperSettings, Failed> {
        Err(NOT_CONFIGURED)
    }

    async fn queue(
        &self,
        _: ConversationCaller,
        _: Option<String>,
    ) -> Result<StoredHelperQueue, Failed> {
        Err(NOT_CONFIGURED)
    }

    async fn show_anyway(
        &self,
        _: ConversationCaller,
        _: ConversationId,
        _: String,
    ) -> Result<OwnerAsk, Failed> {
        Err(NOT_CONFIGURED)
    }

    async fn forget_note(&self, _: ConversationCaller, _: String) -> Result<bool, Failed> {
        Err(NOT_CONFIGURED)
    }
}

#[async_trait]
impl RulesOfProjects for NoConversations {
    async fn read(&self, _: ConversationCaller, _: RulesAsked) -> Result<ProjectRulesRead, Failed> {
        Err(NOT_CONFIGURED)
    }

    async fn change(
        &self,
        _: ConversationCaller,
        _: RuleChangeRequest,
    ) -> Result<RuleChangeOutcome, Failed> {
        Err(NOT_CONFIGURED)
    }
}

const NOT_RUN: NotRun = NotRun {
    code: ConversationErrorCode::ConversationsNotConfigured,
    applied: Applied::No,
    beside: None,
};

#[async_trait]
impl HowItRuns for NoConversations {
    async fn set_model(
        &self,
        _: Opened,
        _: Option<AgentId>,
        _: ConversationModelId,
    ) -> Result<ConversationModelSelection, NotRun> {
        Err(NOT_RUN)
    }

    async fn switch_agent(
        &self,
        _: Opened,
        _: AgentId,
        _: ConversationModelId,
    ) -> Result<Option<ConversationApprovalMode>, NotRun> {
        Err(NOT_RUN)
    }

    async fn set_approval_mode(
        &self,
        _: Opened,
        _: ConversationApprovalMode,
    ) -> Result<ConversationApprovalMode, NotRun> {
        Err(NOT_RUN)
    }

    async fn start_fresh(&self, _: Opened) -> Result<bool, NotRun> {
        Err(NOT_RUN)
    }

    async fn reset_sandbox(
        &self,
        _: Opened,
        _: Option<u64>,
    ) -> Result<ConversationSandboxView, NotRun> {
        Err(NOT_RUN)
    }
}

#[async_trait]
impl WaitingTurns for NoConversations {
    async fn reorder(
        &self,
        _: Opened,
        _: Vec<String>,
    ) -> Result<ConversationReorderOutcome, NotRun> {
        Err(NOT_RUN)
    }

    async fn remove(&self, _: Opened, _: String) -> Result<bool, NotRun> {
        Err(NOT_RUN)
    }

    async fn close(&self, _: Opened) -> Result<(), NotRun> {
        Err(NOT_RUN)
    }
}
