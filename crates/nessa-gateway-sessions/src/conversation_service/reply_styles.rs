use async_trait::async_trait;
use nessa_contract_sessions::methods::{ReplyStylesGet, ReplyStylesSet};
use nessa_conversation::application::{ConversationCaller, ConversationError, ConversationService};
use nessa_conversation::domain::{ChannelId, ReplyStyle, ReplyStyleSettings, StyleRole};
use nessa_product_values::Method;

use super::told;
use crate::reply_styles::{ReplyStyleChoices, StylesFailed};

pub struct ServiceReplyStyles(pub ConversationService);

fn failed(method: &'static str, error: ConversationError) -> StylesFailed {
    told(method, &error);
    match error {
        ConversationError::ChannelNotFound => StylesFailed::ChannelNotFound,
        _ => StylesFailed::Unavailable,
    }
}

#[async_trait]
impl ReplyStyleChoices for ServiceReplyStyles {
    async fn read(
        &self,
        by: ConversationCaller,
        channel: Option<ChannelId>,
    ) -> Result<ReplyStyleSettings, StylesFailed> {
        self.0
            .reply_styles(&by, channel)
            .await
            .map_err(|error| failed(ReplyStylesGet::NAME, error))
    }

    async fn choose(
        &self,
        by: ConversationCaller,
        channel: Option<ChannelId>,
        role: StyleRole,
        choice: Option<ReplyStyle>,
    ) -> Result<ReplyStyleSettings, StylesFailed> {
        self.0
            .set_reply_style(&by, channel, role, choice)
            .await
            .map_err(|error| failed(ReplyStylesSet::NAME, error))
    }
}
