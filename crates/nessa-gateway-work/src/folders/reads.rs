use async_trait::async_trait;
use nessa_artifacts::application::Folder;
use nessa_auth::domain::OwnerRef;
use nessa_conversation::domain::ChannelId;
use nessa_conversation::library_wire::place_told;
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::Method;
use nessa_protocol::product::generated::{
    ArtifactFolder, ArtifactReach, FolderListParams, FolderListResult,
};
use nessa_protocol::product::methods::{FolderList, FolderListError};

use super::{malformed, FoldersArea, Unread};

const FOLDER_PAGE: usize = 50;

fn shown(folder: Folder) -> ArtifactFolder {
    ArtifactFolder {
        folder_id: folder.id.to_string(),
        name: folder.name.as_str().to_owned(),
        place: place_told(&folder.place),
        channel_id: folder.project.map(|project| project.as_str().to_owned()),
        reach: match folder.owner.subject() {
            OwnerRef::Person(_) => ArtifactReach::Own,
            OwnerRef::Group(_) => ArtifactReach::Group,
        },
        change: folder.change,
    }
}

#[async_trait]
impl Handle<FolderList> for FoldersArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: FolderListParams,
    ) -> Result<FolderListResult, Refused<FolderListError>> {
        let reader = self.acting(caller, FolderList::NAME).await?;
        let project = params
            .channel_id
            .map(|channel| ChannelId::new(&channel).map_err(|_| malformed()))
            .transpose()?;
        let after = match params.cursor {
            Some(cursor) => cursor
                .parse()
                .ok()
                .filter(|after: &u64| *after > 0)
                .ok_or_else(malformed)?,
            None => 0,
        };
        let page = self
            .library
            .folders(reader, project, after, FOLDER_PAGE)
            .await
            .map_err(|Unread| Refused::Because(FolderListError::LibraryStorageUnavailable))?;
        Ok(FolderListResult {
            folders: page.folders.into_iter().map(shown).collect(),
            next: page.next.map(|next| next.to_string()),
        })
    }
}
