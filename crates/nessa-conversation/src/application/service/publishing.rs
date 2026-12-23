pub(super) mod artifact_changes;
pub(super) mod artifact_comments;
pub(super) mod artifact_library;
pub(super) mod artifact_opened;
pub(super) mod artifact_readers;
pub(super) mod artifact_reads;
pub(super) mod artifacts;
pub(super) mod library_places;
pub(super) mod live_documents;
pub(super) mod publish_file;
pub(super) mod publish_page;

use std::sync::{Arc, OnceLock};

pub(super) struct PublishingState {
    agent_pages: OnceLock<Arc<dyn crate::application::AgentPages>>,
    artifact_store: OnceLock<artifacts::BoundArtifacts>,
    live_docs: OnceLock<Arc<nessa_docs::application::LiveDocs>>,
    publishes: tokio::sync::Semaphore,
    folder_files: OnceLock<Arc<dyn crate::application::FolderFiles>>,
}

impl PublishingState {
    pub(super) fn new() -> Self {
        Self {
            agent_pages: OnceLock::new(),
            artifact_store: OnceLock::new(),
            live_docs: OnceLock::new(),
            publishes: tokio::sync::Semaphore::new(publish_file::MAX_PUBLISHES),
            folder_files: OnceLock::new(),
        }
    }
}
