mod changes;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_artifacts::application::ChatArtifacts;
use nessa_gateway_frame::Routes;
use nessa_protocol::product::methods::{
    ConversationArchive, ConversationDelete, ConversationRename, ConversationUnarchive,
};
use nessa_session_view::domain::ConversationTitle;

use crate::door::{ChatDoor, Opened};
use crate::failed::Failed;

#[async_trait]
pub trait ChatUpkeep: Send + Sync {
    async fn rename(&self, chat: Opened, title: ConversationTitle) -> Result<bool, Failed>;

    async fn archive(&self, chat: Opened, archived: bool) -> Result<bool, Failed>;

    async fn delete(&self, chat: Opened, artifacts: ChatArtifacts) -> Result<bool, Failed>;
}

pub struct UpkeepArea {
    pub door: Arc<dyn ChatDoor>,
    pub upkeep: Arc<dyn ChatUpkeep>,
}

impl UpkeepArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<ConversationRename, _>(&area)
            .on::<ConversationArchive, _>(&area)
            .on::<ConversationUnarchive, _>(&area)
            .on::<ConversationDelete, _>(&area)
    }
}
