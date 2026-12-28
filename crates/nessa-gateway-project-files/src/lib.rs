#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

#[cfg(feature = "contract-tests")]
pub mod contract_tests;
mod conversation_service;
mod fit;
mod handlers;
#[cfg(feature = "contract-tests")]
pub mod stand_ins;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_changes::application::{
    Branches, FilePart, FolderRefusal, Found, ListedEntry, ProjectBranch, SearchHit,
};
use nessa_contract_sessions::methods::{
    ProjectFilesGetBranch, ProjectFilesList, ProjectFilesRead, ProjectFilesSearch,
    ProjectsListBranches,
};
use nessa_conversation::application::ConversationCaller;
use nessa_conversation::domain::ChannelId;
use nessa_gateway_frame::Routes;

pub use conversation_service::ServiceProjectFiles;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilesRefused {
    NoProject,
    Unavailable,
    Folder(FolderRefusal),
}

impl From<FolderRefusal> for FilesRefused {
    fn from(refusal: FolderRefusal) -> Self {
        Self::Folder(refusal)
    }
}

#[async_trait]
pub trait FilesOfProjects: Send + Sync {
    async fn list(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
        path: &str,
        after: Option<&str>,
    ) -> Result<Vec<ListedEntry>, FilesRefused>;

    async fn search(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
        words: &str,
    ) -> Result<Found<SearchHit>, FilesRefused>;

    async fn read(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
        path: &str,
        offset: u64,
        most: u64,
    ) -> Result<Option<FilePart>, FilesRefused>;

    async fn branch(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
    ) -> Result<ProjectBranch, FilesRefused>;

    async fn branches(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
    ) -> Result<Branches, FilesRefused>;
}

pub struct ProjectFilesArea {
    pub files: Arc<dyn FilesOfProjects>,
}

impl ProjectFilesArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<ProjectFilesList, _>(&area)
            .on::<ProjectFilesSearch, _>(&area)
            .on::<ProjectFilesRead, _>(&area)
            .on::<ProjectFilesGetBranch, _>(&area)
            .on::<ProjectsListBranches, _>(&area)
    }
}
