use async_trait::async_trait;
use nessa_artifacts::application::ChatArtifacts;
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_conversation::application::{
    ConversationCaller, ConversationError, DecisionForCall, ListedPermissionRule, RulePrincipal,
    VoiceRead, VoiceReadAnswer,
};
use nessa_conversation::domain::{ChannelId, ReplyStyle, ReplyStyleSettings, StyleRole};
use nessa_product_values::Applied;
use nessa_protocol::product_contract::generated::ConversationErrorCode;
use nessa_session_view::domain::{ConversationId, ConversationTitle};

use crate::door::Opened;
use crate::permission_rules::{KeptRules, RulesFailed};
use crate::reply_styles::{ReplyStyleChoices, StylesFailed};
use crate::upkeep::{ChatUpkeep, Failed};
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
