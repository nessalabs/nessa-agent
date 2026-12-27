pub(super) mod artifacts;
pub(super) mod publish_page;

use std::sync::{Arc, OnceLock};

pub(super) struct PublishingState {
    agent_pages: OnceLock<Arc<dyn crate::application::AgentPages>>,
    folder_files: OnceLock<Arc<dyn crate::application::FolderFiles>>,
}

impl PublishingState {
    pub(super) fn new() -> Self {
        Self {
            agent_pages: OnceLock::new(),
            folder_files: OnceLock::new(),
        }
    }
}
