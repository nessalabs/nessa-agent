use async_trait::async_trait;
use nessa_changes::application::{
    Branches, FilePart, Found, ListedEntry, ProjectBranch, SearchHit,
};
use nessa_conversation::application::{
    ChannelError, ConversationCaller, ConversationService, ProjectFolder,
};
use nessa_conversation::domain::ChannelId;

use crate::{FilesOfProjects, FilesRefused};

pub struct ServiceProjectFiles(pub Option<ConversationService>);

impl ServiceProjectFiles {
    async fn folder(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
    ) -> Result<ProjectFolder, FilesRefused> {
        let service = self.0.as_ref().ok_or(FilesRefused::Unavailable)?;
        let folder = service.project_folder(by, project).await;
        folder.map_err(|error| match error {
            ChannelError::Forbidden => FilesRefused::NoProject,
            _ => FilesRefused::Unavailable,
        })
    }
}

#[async_trait]
impl FilesOfProjects for ServiceProjectFiles {
    async fn list(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
        path: &str,
        after: Option<&str>,
    ) -> Result<Vec<ListedEntry>, FilesRefused> {
        let ProjectFolder { files, folder } = self.folder(by, project).await?;
        Ok(files.list(&folder, path, after).await?)
    }

    async fn search(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
        words: &str,
    ) -> Result<Found<SearchHit>, FilesRefused> {
        let ProjectFolder { files, folder } = self.folder(by, project).await?;
        Ok(files.search(&folder, words).await?)
    }

    async fn read(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
        path: &str,
        offset: u64,
        most: u64,
    ) -> Result<Option<FilePart>, FilesRefused> {
        let ProjectFolder { files, folder } = self.folder(by, project).await?;
        Ok(files.read(&folder, path, offset, most).await?)
    }

    async fn branch(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
    ) -> Result<ProjectBranch, FilesRefused> {
        let ProjectFolder { files, folder } = self.folder(by, project).await?;
        Ok(files.branch(&folder).await?)
    }

    async fn branches(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
    ) -> Result<Branches, FilesRefused> {
        let ProjectFolder { files, folder } = self.folder(by, project).await?;
        Ok(files.branches(&folder).await?)
    }
}
