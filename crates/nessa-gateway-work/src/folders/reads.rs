use async_trait::async_trait;
use nessa_artifacts::application::Folder;
use nessa_auth_ports::domain::OwnerRef;
use nessa_chat_artifacts::library_wire::place_told;
use nessa_contract_work::methods::{FoldersList, FoldersListError};
use nessa_contract_work::shapes::{
    ArtifactFolder, ArtifactReach, FoldersListParams, FoldersListResult,
};
use nessa_conversation::domain::ChannelId;
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::Method;
use nessa_product_values::SharedRefusal;

use super::{malformed, FoldersArea, Unread};

const FOLDER_PAGE: usize = 50;

fn shown(folder: Folder) -> ArtifactFolder {
    ArtifactFolder {
        folder_id: folder.id.to_string(),
        name: folder.name.as_str().to_owned(),
        place: place_told(&folder.place),
        project_id: folder.project.map(|project| project.as_str().to_owned()),
        reach: match folder.owner.subject() {
            OwnerRef::Person(_) => ArtifactReach::Own,
            OwnerRef::Group(_) => ArtifactReach::Group,
        },
        revision: folder.change,
    }
}

#[async_trait]
impl Handle<FoldersList> for FoldersArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: FoldersListParams,
    ) -> Result<FoldersListResult, Refused<FoldersListError>> {
        let (reader, library) = self.acting(caller, FoldersList::NAME).await?;
        let project = params
            .project_id
            .map(|channel| ChannelId::new(&channel).map_err(|_| malformed()))
            .transpose()?;
        let after = match params.after {
            Some(cursor) => cursor
                .parse()
                .ok()
                .filter(|after: &u64| *after > 0)
                .ok_or_else(malformed)?,
            None => 0,
        };
        let page = library
            .folders(reader, project, after, FOLDER_PAGE)
            .await
            .map_err(|Unread| Refused::Shared(SharedRefusal::Unavailable))?;
        Ok(FoldersListResult {
            items: page.folders.into_iter().map(shown).collect(),
            next: page.next.map(|next| next.to_string()),
        })
    }
}
