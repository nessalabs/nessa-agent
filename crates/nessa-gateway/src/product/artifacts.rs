use super::{
    artifact_comments::{self, CommentTarget},
    conversation::{artifact_read, caller, conversation_failure, conversation_id, read_ask},
    read_access::library_reader,
    socket::{failure, is_guest, success},
    state::ProductRouteState,
};
use crate::conversation::application::{
    error_code, ArtifactChatRow, ArtifactChatsPage, ArtifactReach, CommentAsk, ConversationError,
    ConversationService, LibraryChange, LibraryRefusal,
};
use crate::conversation::library_wire::{place_asked, place_told};
use crate::product::method_list::ProductMethod;
use nessa_agent_domain::common::value_objects::{MediaType, Sha256Digest};
use nessa_agent_ports::agent_execution::sessions::{ArtifactName, PublishedFile};
use nessa_artifacts::domain::Place;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_contract_work::shapes::{
    ArtifactChat, ArtifactChatsParams, ArtifactChatsResult, ArtifactCommentParams,
    ArtifactCommentsParams, ArtifactCreateParams, ArtifactDeleteParams, ArtifactLinkParams,
    ArtifactMoveParams, ArtifactPlacement, ArtifactReadParams, ArtifactRenameParams,
    ArtifactRepliesParams, ArtifactReplyParams, ArtifactResolveParams, LibraryChangeResult,
    LibraryErrorCode,
};
use nessa_product_values::shapes::ArtifactPlace;
use nessa_product_values::shapes::ConversationErrorCode;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use serde::de::DeserializeOwned;
use serde_json::Value;

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    if let Err(code) = library_reader(state, session).await {
        return failure(&frame.id, code);
    }
    let Some(method) = ProductMethod::parse(&frame.method) else {
        return failure(&frame.id, LibraryErrorCode::InvalidRequest.as_str());
    };
    let Some(service) = state.conversation.service.as_ref() else {
        return not_configured(&frame.id);
    };
    let RequestFrame { id, params, .. } = frame;
    match change(service, session, &id, method, params).await {
        Ok(answer) => answer,
        Err(error) => failure(&id, library_code(&error).as_str()),
    }
}

async fn change(
    service: &ConversationService,
    session: &AuthenticatedSession,
    frame_id: &str,
    method: ProductMethod,
    params: Value,
) -> Result<OutgoingMessage, ConversationError> {
    let (request_id, applied) = match method {
        ProductMethod::ArtifactDelete => {
            let params: ArtifactDeleteParams = read(params)?;
            let artifact = artifact_comments::artifact(&params.artifact_id)?;
            service
                .delete_artifact(caller(session, params.request_id.clone()), artifact)
                .await?;
            (params.request_id, true)
        }
        ProductMethod::ArtifactChats => {
            let params: ArtifactChatsParams = read(params)?;
            let artifact = artifact_comments::artifact(&params.artifact_id)?;
            let after = params.cursor.as_deref().map(conversation_id).transpose()?;
            let page = service
                .artifact_chats(&caller(session, frame_id.to_owned()), artifact, after)
                .await?;
            return Ok(success(frame_id, &chats(params.artifact_id, page)));
        }
        ProductMethod::ArtifactCreate => {
            let params: ArtifactCreateParams = read(params)?;
            let made = service
                .create_artifact(
                    caller(session, params.request_id.clone()),
                    name(params.name)?,
                    place(&params.place)?,
                )
                .await?;
            let placement = ArtifactPlacement {
                request_id: params.request_id,
                artifact_id: made.id.to_string(),
                name: made.name.as_str().to_owned(),
                place: place_told(&made.place),
                change: made.change,
            };
            return Ok(success(frame_id, &placement));
        }
        ProductMethod::ArtifactRename => {
            let params: ArtifactRenameParams = read(params)?;
            let change = LibraryChange::RenameArtifact {
                id: artifact_comments::artifact(&params.artifact_id)?,
                expected: name(params.expected_name)?,
                name: name(params.name)?,
            };
            return arrange(service, session, frame_id, params.request_id, change).await;
        }
        ProductMethod::ArtifactMove => {
            let params: ArtifactMoveParams = read(params)?;
            let change = LibraryChange::MoveArtifact {
                id: artifact_comments::artifact(&params.artifact_id)?,
                place: place(&params.place)?,
            };
            return arrange(service, session, frame_id, params.request_id, change).await;
        }
        method => {
            let params: ArtifactLinkParams = read(params)?;
            let artifact = artifact_comments::artifact(&params.artifact_id)?;
            let chat = conversation_id(&params.conversation_id)?;
            let caller = caller(session, params.request_id.clone());
            let applied = if method == ProductMethod::ArtifactLink {
                service.link_artifact(caller, artifact, chat).await?
            } else {
                service.unlink_artifact(caller, artifact, chat).await?
            };
            (params.request_id, applied)
        }
    };
    Ok(success(
        frame_id,
        &LibraryChangeResult {
            request_id,
            applied,
        },
    ))
}

async fn arrange(
    service: &ConversationService,
    session: &AuthenticatedSession,
    frame_id: &str,
    request_id: String,
    change: LibraryChange,
) -> Result<OutgoingMessage, ConversationError> {
    let arranged = service
        .change_library(caller(session, request_id.clone()), change)
        .await?;
    Ok(success(
        frame_id,
        &ArtifactPlacement {
            request_id,
            artifact_id: arranged.item,
            name: arranged.name.as_str().to_owned(),
            place: place_told(&arranged.place),
            change: arranged.change,
        },
    ))
}

fn chats(artifact_id: String, page: ArtifactChatsPage) -> ArtifactChatsResult {
    ArtifactChatsResult {
        artifact_id,
        chats: page
            .rows
            .into_iter()
            .map(|ArtifactChatRow { link, made, title }| ArtifactChat {
                conversation_id: link.conversation.to_string(),
                title,
                made,
                linked_at: link.linked_at_ms,
            })
            .collect(),
        next: page.next.map(|chat| chat.to_string()),
    }
}

pub(super) fn library_code(error: &ConversationError) -> LibraryErrorCode {
    match error {
        ConversationError::ArtifactNotFound => LibraryErrorCode::ArtifactNotFound,
        ConversationError::NotFound | ConversationError::Deleted => {
            LibraryErrorCode::ConversationNotFound
        }
        ConversationError::OutputsFull => LibraryErrorCode::LinksFull,
        ConversationError::ChannelNotFound => LibraryErrorCode::ProjectNotFound,
        ConversationError::StaleVersion => LibraryErrorCode::StaleChange,
        ConversationError::Library(refusal) => match refusal {
            LibraryRefusal::FolderNotFound => LibraryErrorCode::FolderNotFound,
            LibraryRefusal::FolderLoop => LibraryErrorCode::FolderCycle,
            LibraryRefusal::Full => LibraryErrorCode::LibraryLimitReached,
            LibraryRefusal::OtherOwner => LibraryErrorCode::DifferentOwner,
            LibraryRefusal::KindChanged => LibraryErrorCode::TypeChanged,
        },
        ConversationError::Quota => LibraryErrorCode::ArtifactStorageFull,
        ConversationError::IdempotencyConflict => LibraryErrorCode::RequestConflict,
        ConversationError::Audit => LibraryErrorCode::LibraryAuditUnavailable,
        ConversationError::InvalidInput => LibraryErrorCode::InvalidRequest,
        _ => LibraryErrorCode::LibraryStorageUnavailable,
    }
}

pub(super) fn names_no_chat(frame: &RequestFrame) -> bool {
    frame.params.get("conversationId").is_none()
}

pub(super) async fn dispatch_without_chat(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    if let Err(code) = own_session(state, session).await {
        return failure(&frame.id, code);
    }
    let Some(service) = state.conversation.service.as_ref() else {
        return not_configured(&frame.id);
    };
    let id = frame.id.clone();
    match without_chat(state, session, service, frame).await {
        Ok(answer) => answer,
        Err(error) => conversation_failure(&id, error),
    }
}

pub(super) async fn own_session(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
) -> Result<(), &'static str> {
    if is_guest(session) {
        return Err(ConversationErrorCode::InvalidRequest.as_str());
    }
    library_reader(state, session).await
}

async fn without_chat(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    service: &ConversationService,
    frame: RequestFrame,
) -> Result<OutgoingMessage, ConversationError> {
    let RequestFrame {
        id, method, params, ..
    } = frame;
    let target = |request_id: &str, artifact_id: &str| {
        Ok::<_, ConversationError>(CommentTarget {
            reach: ArtifactReach::Artifact,
            caller: caller(session, request_id.to_owned()),
            actor: caller(session, request_id.to_owned()),
            artifact: artifact_comments::artifact(artifact_id)?,
        })
    };
    let (target, ask): (CommentTarget, CommentAsk) = match ProductMethod::parse(&method) {
        Some(ProductMethod::ArtifactGet | ProductMethod::ArtifactVersions) => {
            let (_, artifact, after) = read_ask(&method, params)?;
            let reach = ArtifactReach::Artifact;
            let ask = (artifact, after);
            return artifact_read(state, session, service, (&id, &method), &reach, ask).await;
        }
        Some(ProductMethod::ArtifactComments) => {
            let params: ArtifactCommentsParams = read(params)?;
            let after = params
                .cursor
                .as_deref()
                .map(artifact_comments::cursor)
                .transpose()?;
            let target = target(&id, &params.artifact_id)?;
            return artifact_comments::read(state, session, service, &id, target, after).await;
        }
        Some(ProductMethod::ArtifactReplies) => {
            let params: ArtifactRepliesParams = read(params)?;
            let page = (
                artifact_comments::comment_id(&params.comment_id)?,
                artifact_comments::cursor(&params.before)?,
            );
            let target = target(&id, &params.artifact_id)?;
            return artifact_comments::replies(state, session, service, &id, target, page).await;
        }
        Some(ProductMethod::ArtifactComment) => {
            let params: ArtifactCommentParams = read(params)?;
            (
                target(&params.request_id, &params.artifact_id)?,
                artifact_comments::thread_ask(&params)?,
            )
        }
        Some(ProductMethod::ArtifactReply) => {
            let params: ArtifactReplyParams = read(params)?;
            (
                target(&params.request_id, &params.artifact_id)?,
                artifact_comments::reply_ask(&params)?,
            )
        }
        Some(ProductMethod::ArtifactResolve) => {
            let params: ArtifactResolveParams = read(params)?;
            (
                target(&params.request_id, &params.artifact_id)?,
                artifact_comments::resolve_ask(&params)?,
            )
        }
        _ => return Err(ConversationError::InvalidInput),
    };
    artifact_comments::write(state, session, service, &id, target, ask).await
}

pub(super) async fn read_file(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame_id: &str,
    params: ArtifactReadParams,
) -> OutgoingMessage {
    if let Err(code) = own_session(state, session).await {
        return failure(frame_id, code);
    }
    let Some(service) = state.conversation.service.as_ref() else {
        return not_configured(frame_id);
    };
    let read = async {
        let artifact = params
            .artifact_id
            .as_deref()
            .ok_or(ConversationError::InvalidInput)?;
        let artifact = artifact_comments::artifact(artifact)?;
        let max_bytes =
            usize::try_from(params.max_bytes).map_err(|_| ConversationError::InvalidInput)?;
        service
            .read_artifact_file(
                &caller(session, frame_id.to_owned()),
                artifact,
                &named_file(&params).ok_or(ConversationError::InvalidInput)?,
                params.offset,
                max_bytes,
            )
            .await
    };
    match read.await {
        Ok(bytes) => super::attachment::read_success(frame_id, params.offset, &bytes),
        Err(error) => failure(frame_id, error_code(&error).as_str()),
    }
}

fn named_file(params: &ArtifactReadParams) -> Option<PublishedFile> {
    PublishedFile::new(
        Sha256Digest::parse(&params.digest).ok()?,
        MediaType::parse(&params.mime_type).ok()?,
        params.size,
    )
    .ok()
}

fn place(asked: &ArtifactPlace) -> Result<Place, ConversationError> {
    place_asked(asked).ok_or(ConversationError::InvalidInput)
}

fn name(asked: String) -> Result<ArtifactName, ConversationError> {
    ArtifactName::new(asked).map_err(|_| ConversationError::InvalidInput)
}

pub(super) fn read<T: DeserializeOwned>(params: Value) -> Result<T, ConversationError> {
    serde_json::from_value(params).map_err(|_| ConversationError::InvalidInput)
}

pub(super) fn not_configured(frame_id: &str) -> OutgoingMessage {
    failure(
        frame_id,
        ConversationErrorCode::ConversationsNotConfigured.as_str(),
    )
}

#[cfg(test)]
#[path = "../../tests/product/artifacts.rs"]
mod tests;
