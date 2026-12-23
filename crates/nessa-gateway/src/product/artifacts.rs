use super::{
    conversation::caller,
    read_access::library_reader,
    socket::{failure, is_guest},
    state::ProductRouteState,
};
use crate::conversation::application::{error_code, ConversationError};
use nessa_agent_domain::common::value_objects::{MediaType, Sha256Digest};
use nessa_agent_ports::agent_execution::sessions::{ArtifactId, PublishedFile};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_protocol::product::generated::ArtifactReadParams;
use nessa_protocol::product_contract::generated::ConversationErrorCode;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};

pub(super) fn names_no_chat(frame: &RequestFrame) -> bool {
    frame.params.get("conversationId").is_none()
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
        let artifact = ArtifactId::parse(artifact).map_err(|_| ConversationError::InvalidInput)?;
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

pub(super) fn not_configured(frame_id: &str) -> OutgoingMessage {
    failure(
        frame_id,
        ConversationErrorCode::ConversationsNotConfigured.as_str(),
    )
}

#[cfg(test)]
#[path = "../../tests/product/artifacts.rs"]
mod tests;
