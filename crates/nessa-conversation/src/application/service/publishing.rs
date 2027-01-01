pub(super) mod artifacts;
pub(super) mod publish_page;

use std::sync::Arc;

pub(super) struct PublishingState {
    parts: Option<Arc<dyn nessa_chat_ports::ChatParts>>,
    agent_pages: Option<Arc<dyn crate::application::AgentPages>>,
    pub(super) folder_files: Option<Arc<dyn crate::application::FolderFiles>>,
}

impl PublishingState {
    pub(super) fn new(
        parts: Option<Arc<dyn nessa_chat_ports::ChatParts>>,
        agent_pages: Option<Arc<dyn crate::application::AgentPages>>,
        folder_files: Option<Arc<dyn crate::application::FolderFiles>>,
    ) -> Self {
        Self {
            parts,
            agent_pages,
            folder_files,
        }
    }
}
