use async_trait::async_trait;
use nessa_artifacts::application::ChatArtifacts;
use nessa_conversation::application::{ConversationCaller, ListedPermissionRule, RulePrincipal};
use nessa_conversation::domain::{ChannelId, ReplyStyle, ReplyStyleSettings, StyleRole};
use nessa_product_values::Applied;
use nessa_protocol::conversation::domain::ConversationTitle;
use nessa_protocol::product_contract::generated::ConversationErrorCode;

use crate::door::Opened;
use crate::permission_rules::{KeptRules, RulesFailed};
use crate::reply_styles::{ReplyStyleChoices, StylesFailed};
use crate::upkeep::{ChatUpkeep, Failed};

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
