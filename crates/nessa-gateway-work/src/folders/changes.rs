use async_trait::async_trait;
use nessa_agent_engine::agent_execution::sessions::ArtifactName;
use nessa_artifacts::application::Arranged;
use nessa_artifacts::domain::{FolderId, Place};
use nessa_contract_work::methods::{
    FolderCreate, FolderCreateError, FolderDelete, FolderDeleteError, FolderMove, FolderMoveError,
    FolderRename, FolderRenameError,
};
use nessa_contract_work::shapes::{
    FolderChangeResult, FolderCreateParams, FolderDeleteParams, FolderMoveParams, FolderPlacement,
    FolderRenameParams, LibraryChangeResult,
};
use nessa_conversation::application::{ConversationCaller, LibraryChange};
use nessa_conversation::library_wire::{place_asked, place_told};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::shapes::ArtifactPlace;

use super::refusals::{unchanged, Unchanged};
use super::{malformed, FoldersArea, Library};

async fn arrange<E: Unchanged>(
    library: &dyn Library,
    by: ConversationCaller,
    change: LibraryChange,
) -> Result<Arranged, Refused<E>> {
    library.arrange(by, change).await.map_err(unchanged)
}

fn folder<E>(id: &str) -> Result<FolderId, Refused<E>> {
    FolderId::parse(id).ok_or_else(malformed)
}

fn name<E>(name: String) -> Result<ArtifactName, Refused<E>> {
    ArtifactName::new(name).map_err(|_| malformed())
}

fn place<E>(place: &ArtifactPlace) -> Result<Place, Refused<E>> {
    place_asked(place).ok_or_else(malformed)
}

fn answer(request_id: String, arranged: Arranged) -> FolderChangeResult {
    FolderChangeResult {
        request_id,
        folder: FolderPlacement {
            folder_id: arranged.item,
            name: arranged.name.as_str().to_owned(),
            place: place_told(&arranged.place),
            change: arranged.change,
        },
    }
}

#[async_trait]
impl Handle<FolderCreate> for FoldersArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: FolderCreateParams,
    ) -> Result<FolderChangeResult, Refused<FolderCreateError>> {
        let (by, library) = self.acting(caller, &params.request_id).await?;
        let change = LibraryChange::NewFolder {
            name: name(params.name)?,
            place: place(&params.place)?,
        };
        let arranged = arrange(library, by, change).await?;
        Ok(answer(params.request_id, arranged))
    }
}

#[async_trait]
impl Handle<FolderRename> for FoldersArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: FolderRenameParams,
    ) -> Result<FolderChangeResult, Refused<FolderRenameError>> {
        let (by, library) = self.acting(caller, &params.request_id).await?;
        let change = LibraryChange::RenameFolder {
            id: folder(&params.folder_id)?,
            expected: name(params.expected_name)?,
            name: name(params.name)?,
        };
        let arranged = arrange(library, by, change).await?;
        Ok(answer(params.request_id, arranged))
    }
}

#[async_trait]
impl Handle<FolderMove> for FoldersArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: FolderMoveParams,
    ) -> Result<FolderChangeResult, Refused<FolderMoveError>> {
        let (by, library) = self.acting(caller, &params.request_id).await?;
        let change = LibraryChange::MoveFolder {
            id: folder(&params.folder_id)?,
            place: place(&params.place)?,
        };
        let arranged = arrange(library, by, change).await?;
        Ok(answer(params.request_id, arranged))
    }
}

#[async_trait]
impl Handle<FolderDelete> for FoldersArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: FolderDeleteParams,
    ) -> Result<LibraryChangeResult, Refused<FolderDeleteError>> {
        let (by, library) = self.acting(caller, &params.request_id).await?;
        let change = LibraryChange::DeleteFolder {
            id: folder(&params.folder_id)?,
        };
        let arranged = arrange(library, by, change).await?;
        Ok(LibraryChangeResult {
            request_id: params.request_id,
            applied: arranged.applied,
        })
    }
}
