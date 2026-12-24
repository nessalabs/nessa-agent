use super::{
    socket::{failure, success},
    state::ProductRouteState,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_agent_domain::common::value_objects::Sha256Digest;
use nessa_attachments::application::HeldReadError;
use nessa_attachments::domain::{Attachment, MediaType};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_contract_work::shapes::{ArtifactReadParams, ArtifactReadResult};
use nessa_product_values::shapes::ConversationErrorCode;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_session_view::domain::ConversationId;

/// `artifact.read`: one range of a file the conversation holds.
///
/// The caller is admitted to the conversation first, as `conversation.read`
/// admits it, so a paired device reads only what it was shared, and an
/// ungranted conversation answers `conversation_not_found` as one that does
/// not exist does. What it may read there is the hold's to say
/// ([`nessa_attachments::application::HeldReads`]): only in a conversation
/// that is the caller's, as for an upload, and only exactly the file it
/// keeps now, named by digest, media type and size. A peer gateway signs in
/// as itself; `grant.artifact_read` admits the range when its grant includes
/// read. A chat that exists only in a peer cache has no local hold. Its
/// range is read from the peer that granted it, for the catalogue owner
/// Cedar admits.
pub(super) async fn dispatch_read(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Ok(params) = serde_json::from_value::<ArtifactReadParams>(frame.params) else {
        return failure(&frame.id, ConversationErrorCode::InvalidRequest.as_str());
    };
    if params.conversation_id.is_none() {
        return super::artifacts::read_file(state, session, &frame.id, params).await;
    }
    let Some((conversation, stored, offset, max_bytes)) = read_request(params) else {
        return failure(&frame.id, ConversationErrorCode::InvalidRequest.as_str());
    };
    if let Err(code) = super::read_access::admit_conversation(state, session, &conversation).await {
        return failure(&frame.id, code);
    }
    if let Some(reads) = state.files.held_reads.as_ref() {
        let context = session.context();
        match super::read_access::peer_artifact_read(state, session, &conversation).await {
            Ok(Some(())) => {
                return match reads
                    .read_admitted(
                        context.organization_id(),
                        &conversation,
                        &stored,
                        offset,
                        max_bytes,
                    )
                    .await
                {
                    Ok(bytes) => read_success(&frame.id, offset, bytes.as_bytes()),
                    Err(HeldReadError::NotHeld) => {
                        read_published(state, &frame.id, &conversation, &stored, offset, max_bytes)
                            .await
                    }
                    Err(error) => failure(&frame.id, read_error_code(error).as_str()),
                };
            }
            Ok(None) => {}
            Err(code) => return failure(&frame.id, code),
        }
        match reads
            .read(
                context.organization_id(),
                context.principal_id(),
                &conversation,
                &stored,
                offset,
                max_bytes,
            )
            .await
        {
            Ok(bytes) => return read_success(&frame.id, offset, bytes.as_bytes()),
            // A shared chat has no local metadata row. The peer that granted
            // it still holds the file.
            Err(HeldReadError::ConversationNotFound) => {}
            Err(HeldReadError::NotHeld) => {
                return read_published(state, &frame.id, &conversation, &stored, offset, max_bytes)
                    .await;
            }
            Err(error) => return failure(&frame.id, read_error_code(error).as_str()),
        }
    }
    match super::shared_chat::read_shared_file(
        state,
        session,
        &conversation,
        super::shared_chat::SharedFileRequest {
            digest: stored.digest().to_string(),
            media_type: stored.media_type().as_str().to_owned(),
            size: stored.size(),
            offset,
            max_bytes,
        },
    )
    .await
    {
        Ok(super::shared_chat::SharedFileRead::Range(bytes)) => {
            read_success(&frame.id, offset, &bytes)
        }
        Ok(super::shared_chat::SharedFileRead::NotHeld) => failure(
            &frame.id,
            ConversationErrorCode::AttachmentNotFound.as_str(),
        ),
        Ok(super::shared_chat::SharedFileRead::Missing) => failure(
            &frame.id,
            ConversationErrorCode::ConversationNotFound.as_str(),
        ),
        Ok(super::shared_chat::SharedFileRead::Unavailable) => failure(
            &frame.id,
            ConversationErrorCode::TemporarilyUnavailable.as_str(),
        ),
        Ok(super::shared_chat::SharedFileRead::Elsewhere) if state.files.held_reads.is_some() => {
            failure(
                &frame.id,
                ConversationErrorCode::ConversationNotFound.as_str(),
            )
        }
        Ok(super::shared_chat::SharedFileRead::Elsewhere) => failure(
            &frame.id,
            ConversationErrorCode::ConversationsNotConfigured.as_str(),
        ),
        Err(_) => failure(
            &frame.id,
            ConversationErrorCode::TemporarilyUnavailable.as_str(),
        ),
    }
}

async fn read_published(
    state: &ProductRouteState,
    id: &str,
    conversation: &ConversationId,
    stored: &Attachment,
    offset: u64,
    max_bytes: usize,
) -> OutgoingMessage {
    let not_held = || failure(id, ConversationErrorCode::AttachmentNotFound.as_str());
    let Some(store) = state
        .conversation
        .service
        .as_ref()
        .and_then(|service| service.artifact_store())
    else {
        return not_held();
    };
    let file =
        nessa_agent_domain::common::value_objects::MediaType::parse(stored.media_type().as_str())
            .ok()
            .and_then(|media_type| {
                nessa_agent_ports::agent_execution::sessions::PublishedFile::new(
                    stored.digest(),
                    media_type,
                    stored.size(),
                )
                .ok()
            });
    let Some(file) = file else {
        return not_held();
    };
    match store
        .read_published(conversation.clone(), file, offset, max_bytes)
        .await
    {
        Ok(bytes) => read_success(id, offset, &bytes),
        Err(nessa_artifacts::application::ArtifactStoreError::NotFound) => not_held(),
        Err(_) => failure(id, ConversationErrorCode::TemporarilyUnavailable.as_str()),
    }
}

pub(super) fn read_success(id: &str, offset: u64, bytes: &[u8]) -> OutgoingMessage {
    success(
        id,
        &ArtifactReadResult {
            offset,
            data: STANDARD.encode(bytes),
        },
    )
}

/// The request's conversation, file and range, when each is well formed.
/// The range's bounds are the held reads' to check.
fn read_request(params: ArtifactReadParams) -> Option<(ConversationId, Attachment, u64, usize)> {
    if params.artifact_id.is_some() {
        return None;
    }
    Some((
        ConversationId::new(params.conversation_id.as_deref()?).ok()?,
        Attachment::new(
            Sha256Digest::parse(&params.digest).ok()?,
            MediaType::parse(&params.mime_type).ok()?,
            params.size,
        )
        .ok()?,
        params.offset,
        usize::try_from(params.max_bytes).ok()?,
    ))
}

fn read_error_code(error: HeldReadError) -> ConversationErrorCode {
    match error {
        HeldReadError::InvalidRequest => ConversationErrorCode::InvalidRequest,
        HeldReadError::ConversationNotFound => ConversationErrorCode::ConversationNotFound,
        HeldReadError::ConversationDeleted => ConversationErrorCode::ConversationDeleted,
        HeldReadError::OwnershipUnavailable => ConversationErrorCode::TemporarilyUnavailable,
        HeldReadError::NotHeld => ConversationErrorCode::AttachmentNotFound,
        HeldReadError::Busy => ConversationErrorCode::TemporarilyUnavailable,
        HeldReadError::Unavailable => ConversationErrorCode::AttachmentUnavailable,
    }
}
