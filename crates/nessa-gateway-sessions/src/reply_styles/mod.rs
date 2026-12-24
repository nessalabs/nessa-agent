mod answers;
mod handlers;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_sessions::methods::{ReplyStylesGet, ReplyStylesSet};
use nessa_conversation::application::ConversationCaller;
use nessa_conversation::domain::{ChannelId, ReplyStyle, ReplyStyleSettings, StyleRole};
use nessa_gateway_frame::Routes;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StylesFailed {
    ChannelNotFound,
    NotConfigured,
    Unavailable,
}

#[async_trait]
pub trait ReplyStyleChoices: Send + Sync {
    async fn read(
        &self,
        by: ConversationCaller,
        channel: Option<ChannelId>,
    ) -> Result<ReplyStyleSettings, StylesFailed>;

    async fn choose(
        &self,
        by: ConversationCaller,
        channel: Option<ChannelId>,
        role: StyleRole,
        choice: Option<ReplyStyle>,
    ) -> Result<ReplyStyleSettings, StylesFailed>;
}

pub struct ReplyStyleArea {
    pub styles: Arc<dyn ReplyStyleChoices>,
}

impl ReplyStyleArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<ReplyStylesGet, _>(&area)
            .on::<ReplyStylesSet, _>(&area)
    }
}
