use super::super::{ChannelError, ConversationCaller, ConversationService};
use crate::domain::ChannelId;
use nessa_changes::application::ProjectFiles;
use std::path::PathBuf;
use std::sync::Arc;

pub struct ProjectFolder {
    pub files: Arc<ProjectFiles>,
    pub folder: PathBuf,
}

impl ConversationService {
    pub async fn project_folder(
        &self,
        caller: &ConversationCaller,
        id: &ChannelId,
    ) -> Result<ProjectFolder, ChannelError> {
        let _admission = self.admit().await.map_err(|_| ChannelError::Unavailable)?;
        let found = self.readable_channel(caller, id).await?;
        let files = self.inner.reading.project_files.clone();
        Ok(ProjectFolder {
            files: files.ok_or(ChannelError::NotConfigured)?,
            folder: found.folder().path.as_path().to_path_buf(),
        })
    }
}
