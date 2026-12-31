use crate::artifact_readers::ArtifactReach;
use crate::artifacts::store_error;
use crate::ChatArtifacts;
use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_artifacts::application::{Keeping, KeptPage, PageKeep};
use nessa_chat_ports::{ChatArtifactAction, ChatCaller, ChatPortError};
use nessa_session_view::agent_view::{is_page, page_title, MAX_PAGE_BYTES};

pub const MAX_KEPT_PAGES: usize = 8;

impl ChatArtifacts {
    pub async fn keep_page(
        &self,
        caller: &ChatCaller,
        artifact: ArtifactId,
        version: u32,
        title: &str,
    ) -> Result<Keeping, ChatPortError> {
        let _admission = self.facts().admit().await?;
        caller.actor()?;
        let store = self.artifacts()?;
        let title = page_title(title).ok_or(ChatPortError::InvalidInput)?;
        self.reached_artifact(
            ChatArtifactAction::ArtifactRead,
            &ArtifactReach::Artifact,
            caller,
            artifact,
        )
        .await?;
        let shown = store
            .version(artifact, version)
            .await
            .map_err(store_error)?
            .ok_or(ChatPortError::ArtifactNotFound)?;
        if !is_page(shown.file.media_type().as_str()) || shown.file.size() > MAX_PAGE_BYTES {
            return Err(ChatPortError::InvalidInput);
        }
        store
            .keep_page(PageKeep {
                person: caller.principal_id.as_str().to_owned(),
                artifact,
                version,
                title,
                most: MAX_KEPT_PAGES,
            })
            .await
            .map_err(store_error)
    }

    pub async fn drop_page(
        &self,
        caller: &ChatCaller,
        artifact: ArtifactId,
    ) -> Result<(), ChatPortError> {
        let _admission = self.facts().admit().await?;
        caller.actor()?;
        let person = caller.principal_id.as_str().to_owned();
        let dropped = self.artifacts()?.drop_page(person, artifact).await;
        dropped.map_err(store_error)
    }

    pub async fn kept_pages(&self, caller: &ChatCaller) -> Result<Vec<KeptPage>, ChatPortError> {
        caller.actor()?;
        let person = caller.principal_id.as_str().to_owned();
        let pages = self.artifacts()?.kept_pages(person).await;
        pages.map_err(store_error)
    }
}
