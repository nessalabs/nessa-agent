mod changes;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_artifacts::application::ChatArtifacts;
use nessa_contract_sessions::methods::{
    SessionsArchive, SessionsDelete, SessionsRename, SessionsUnarchive,
};
use nessa_gateway_frame::Routes;
use nessa_session_view::domain::ConversationTitle;

use crate::door::{ChatDoor, Opened};
use crate::failed::Failed;
use crate::set_aside::SetAside;

#[async_trait]
pub trait ChatUpkeep: Send + Sync {
    async fn rename(&self, chat: Opened, title: ConversationTitle) -> Result<bool, Failed>;

    async fn archive(&self, chat: Opened, archived: bool) -> Result<bool, Failed>;

    async fn delete(&self, chat: Opened, artifacts: ChatArtifacts) -> Result<bool, Failed>;
}

pub struct UpkeepArea {
    pub door: Arc<dyn ChatDoor>,
    pub upkeep: Arc<dyn ChatUpkeep>,
    pub set_aside: Arc<dyn SetAside>,
}

impl UpkeepArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<SessionsRename, _>(&area)
            .on::<SessionsArchive, _>(&area)
            .on::<SessionsUnarchive, _>(&area)
            .on::<SessionsDelete, _>(&area)
    }
}
