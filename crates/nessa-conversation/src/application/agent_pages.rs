use async_trait::async_trait;
use nessa_protocol::conversation::view::ConversationPublishAsk;
use nessa_sdk::application::agent_execution::sessions::ArtifactId;

use tokio::sync::watch;

use super::{app_reviews::ReviewAnswerer, ConversationCaller};

pub const PUBLISH_PAGE_TOOL: &str = "publish_page";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageAccessAsk {
    Public,
    Private,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentPublish {
    pub artifact: ArtifactId,
    pub version: Option<u32>,
    pub note: Option<String>,
    pub access: Option<PageAccessAsk>,
    pub name: Option<String>,
    pub together: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadyToPublish {
    pub account: String,
    pub shown: ConversationPublishAsk,
    pub change: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentPublished {
    pub page: String,
    pub url: Option<String>,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotPublished {
    Declined(ReviewAnswerer),
    Nobody,
    TurnEnded(Option<ReviewAnswerer>),
    NotShown,
}

#[async_trait]
pub trait AgentPages: Send + Sync {
    async fn asked(
        &self,
        caller: &ConversationCaller,
        agent: &str,
        ready: &ReadyToPublish,
    ) -> Result<(), String>;

    async fn not_published(
        &self,
        caller: &ConversationCaller,
        agent: &str,
        ready: &ReadyToPublish,
        why: &NotPublished,
    );

    async fn prepare(
        &self,
        caller: &ConversationCaller,
        publish: AgentPublish,
        version: u32,
    ) -> Result<ReadyToPublish, String>;

    async fn publish(
        &self,
        caller: &ConversationCaller,
        agent: &str,
        ready: &ReadyToPublish,
        approved: &ReviewAnswerer,
        stop: watch::Receiver<bool>,
    ) -> Result<AgentPublished, String>;
}
