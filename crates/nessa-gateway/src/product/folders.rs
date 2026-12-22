use super::{
    artifacts::{library_code, not_configured, read},
    conversation::caller,
    read_access::library_reader,
    socket::{failure, success},
    state::ProductRouteState,
};
use crate::conversation::application::{ConversationError, ConversationService, LibraryChange};
use crate::conversation::domain::ChannelId;
use nessa_artifacts::{
    application::{Arranged, Folder},
    domain::{FolderId, Place, ProjectId},
};
use nessa_auth::{application::session::AuthenticatedSession, domain::OwnerRef};
use nessa_protocol::product::generated::{
    ArtifactFolder, ArtifactPlace, ArtifactReach, FolderChangeResult, FolderCreateParams,
    FolderDeleteParams, FolderListParams, FolderListResult, FolderMoveParams, FolderPlacement,
    FolderRenameParams, LibraryChangeResult, ProductMethod,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_sdk::application::agent_execution::sessions::ArtifactName;
use serde_json::Value;

const FOLDER_PAGE: usize = 50;

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    if let Err(code) = library_reader(state, session).await {
        return failure(&frame.id, code);
    }
    let Some(service) = state.conversation.service.as_ref() else {
        return not_configured(&frame.id);
    };
    let RequestFrame {
        id, method, params, ..
    } = frame;
    let answer = match ProductMethod::parse(&method) {
        Some(ProductMethod::FolderList) => list(service, session, &id, params).await,
        Some(ProductMethod::FolderDelete) => delete(service, session, &id, params).await,
        Some(method) => change(service, session, &id, method, params).await,
        None => Err(ConversationError::InvalidInput),
    };
    answer.unwrap_or_else(|error| failure(&id, library_code(&error).as_str()))
}

async fn list(
    service: &ConversationService,
    session: &AuthenticatedSession,
    frame_id: &str,
    params: Value,
) -> Result<OutgoingMessage, ConversationError> {
    let params: FolderListParams = read(params)?;
    let channel = params
        .channel_id
        .map(|channel| ChannelId::new(&channel).map_err(|_| ConversationError::InvalidInput))
        .transpose()?;
    let after = match params.cursor {
        Some(cursor) => cursor
            .parse()
            .ok()
            .filter(|after: &u64| *after > 0)
            .ok_or(ConversationError::InvalidInput)?,
        None => 0,
    };
    let page = service
        .library_folders(
            &caller(session, frame_id.to_owned()),
            channel,
            after,
            FOLDER_PAGE,
        )
        .await?;
    Ok(success(
        frame_id,
        &FolderListResult {
            folders: page.folders.into_iter().map(wire_folder).collect(),
            next: page.next.map(|next| next.to_string()),
        },
    ))
}

async fn delete(
    service: &ConversationService,
    session: &AuthenticatedSession,
    frame_id: &str,
    params: Value,
) -> Result<OutgoingMessage, ConversationError> {
    let params: FolderDeleteParams = read(params)?;
    let change = LibraryChange::DeleteFolder {
        id: folder(&params.folder_id)?,
    };
    let deleted = service
        .change_library(caller(session, params.request_id.clone()), change)
        .await?;
    Ok(success(
        frame_id,
        &LibraryChangeResult {
            request_id: params.request_id,
            applied: deleted.applied,
        },
    ))
}

async fn change(
    service: &ConversationService,
    session: &AuthenticatedSession,
    frame_id: &str,
    method: ProductMethod,
    params: Value,
) -> Result<OutgoingMessage, ConversationError> {
    let (request_id, change) = match method {
        ProductMethod::FolderCreate => {
            let params: FolderCreateParams = read(params)?;
            let change = LibraryChange::NewFolder {
                name: name(params.name)?,
                place: place(params.place)?,
            };
            (params.request_id, change)
        }
        ProductMethod::FolderRename => {
            let params: FolderRenameParams = read(params)?;
            let change = LibraryChange::RenameFolder {
                id: folder(&params.folder_id)?,
                expected: name(params.expected_name)?,
                name: name(params.name)?,
            };
            (params.request_id, change)
        }
        ProductMethod::FolderMove => {
            let params: FolderMoveParams = read(params)?;
            let change = LibraryChange::MoveFolder {
                id: folder(&params.folder_id)?,
                place: place(params.place)?,
            };
            (params.request_id, change)
        }
        _ => return Err(ConversationError::InvalidInput),
    };
    let Arranged {
        item,
        name,
        place,
        change,
        ..
    } = service
        .change_library(caller(session, request_id.clone()), change)
        .await?;
    Ok(success(
        frame_id,
        &FolderChangeResult {
            request_id,
            folder: FolderPlacement {
                folder_id: item,
                name: name.as_str().to_owned(),
                place: wire_place(&place),
                change,
            },
        },
    ))
}

fn folder(id: &str) -> Result<FolderId, ConversationError> {
    FolderId::parse(id).ok_or(ConversationError::InvalidInput)
}

pub(super) fn name(name: String) -> Result<ArtifactName, ConversationError> {
    ArtifactName::new(name).map_err(|_| ConversationError::InvalidInput)
}

pub(super) fn place(place: ArtifactPlace) -> Result<Place, ConversationError> {
    match (place.folder_id, place.channel_id) {
        (None, None) => Ok(Place::Top),
        (Some(id), None) => Ok(Place::Folder(folder(&id)?)),
        (None, Some(channel)) => ChannelId::new(&channel)
            .ok()
            .filter(|channel| !channel.is_default())
            .and_then(|channel| ProjectId::new(channel.as_str()))
            .map(Place::Project)
            .ok_or(ConversationError::InvalidInput),
        (Some(_), Some(_)) => Err(ConversationError::InvalidInput),
    }
}

pub(super) fn wire_place(place: &Place) -> ArtifactPlace {
    ArtifactPlace {
        folder_id: place.folder().map(|id| id.to_string()),
        channel_id: place.project().map(|project| project.as_str().to_owned()),
    }
}

fn wire_folder(folder: Folder) -> ArtifactFolder {
    ArtifactFolder {
        folder_id: folder.id.to_string(),
        name: folder.name.as_str().to_owned(),
        place: wire_place(&folder.place),
        channel_id: folder.project.map(|project| project.as_str().to_owned()),
        reach: match folder.owner.subject() {
            OwnerRef::Person(_) => ArtifactReach::Own,
            OwnerRef::Group(_) => ArtifactReach::Group,
        },
        change: folder.change,
    }
}

#[cfg(test)]
#[path = "../../tests/product/folders.rs"]
mod tests;
