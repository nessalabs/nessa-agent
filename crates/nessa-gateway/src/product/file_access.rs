use nessa_agent_ports::agent_execution::sessions::{ArtifactId, PublishedFile};
use nessa_artifacts::application::ArtifactStoreError;
use nessa_attachments::application::HeldReadError;
use nessa_attachments::domain::{Attachment, MediaType};
use nessa_gateway_frame::Caller;
use nessa_product_values::shapes::SessionErrorCode;
use nessa_session_view::domain::ConversationId;

use super::artifacts::own_session;
use super::conversation::caller as by;
use super::read_access::{admit_conversation, peer_artifact_read};
use super::shared_chat::{read_shared_file, SharedFileRead, SharedFileRequest};
use super::state::ProductRouteState;

pub struct FileAccess(ProductRouteState);

type Bytes = Result<Vec<u8>, &'static str>;

impl FileAccess {
    pub fn over(state: ProductRouteState) -> Self {
        Self(state)
    }

    pub async fn of_an_artifact(
        &self,
        caller: &Caller,
        artifact: ArtifactId,
        file: &PublishedFile,
        offset: u64,
        max_bytes: usize,
    ) -> Bytes {
        own_session(&self.0, caller.session()).await?;
        let artifacts = self.0.conversation.artifacts.as_ref();
        let artifacts = artifacts.ok_or(SessionErrorCode::NotSupported.as_str())?;
        let reader = by(caller.session(), caller.frame().to_owned());
        let reader = nessa_chat_ports::ChatCaller::from(&reader);
        artifacts
            .read_artifact_file(&reader, artifact, file, offset, max_bytes)
            .await
            .map_err(|error| port_error_code(&error).as_str())
    }

    pub async fn of_a_chat(
        &self,
        caller: &Caller,
        conversation: &ConversationId,
        file: &PublishedFile,
        offset: u64,
        max_bytes: usize,
    ) -> Bytes {
        let (state, session) = (&self.0, caller.session());
        let stored = MediaType::parse(file.media_type().as_str())
            .and_then(|declared| Attachment::new(*file.digest(), declared, file.size()))
            .map_err(|_| SessionErrorCode::InvalidRequest.as_str())?;
        admit_conversation(state, session, conversation).await?;
        if let Some(reads) = state.files.held_reads.as_ref() {
            let context = session.context();
            match peer_artifact_read(state, session, conversation).await {
                Ok(Some(())) => {
                    return match reads
                        .read_admitted(
                            context.organization_id(),
                            conversation,
                            &stored,
                            offset,
                            max_bytes,
                        )
                        .await
                    {
                        Ok(bytes) => Ok(bytes.as_bytes().to_vec()),
                        Err(HeldReadError::NotHeld) => {
                            read_published(state, conversation, file, offset, max_bytes).await
                        }
                        Err(error) => Err(read_error_code(error).as_str()),
                    };
                }
                Ok(None) => {}
                Err(code) => return Err(code),
            }
            match reads
                .read(
                    context.organization_id(),
                    context.principal_id(),
                    conversation,
                    &stored,
                    offset,
                    max_bytes,
                )
                .await
            {
                Ok(bytes) => return Ok(bytes.as_bytes().to_vec()),
                Err(HeldReadError::ConversationNotFound) => {}
                Err(HeldReadError::NotHeld) => {
                    return read_published(state, conversation, file, offset, max_bytes).await;
                }
                Err(error) => return Err(read_error_code(error).as_str()),
            }
        }
        match read_shared_file(
            state,
            session,
            conversation,
            SharedFileRequest {
                digest: stored.digest().to_string(),
                media_type: stored.media_type().as_str().to_owned(),
                size: stored.size(),
                offset,
                max_bytes,
            },
        )
        .await
        {
            Ok(SharedFileRead::Range(bytes)) => Ok(bytes),
            Ok(SharedFileRead::NotHeld) => Err(SessionErrorCode::AttachmentNotFound.as_str()),
            Ok(SharedFileRead::Missing) => Err(SessionErrorCode::SessionNotFound.as_str()),
            Ok(SharedFileRead::Unavailable) => Err(SessionErrorCode::Busy.as_str()),
            Ok(SharedFileRead::Elsewhere) if state.files.held_reads.is_some() => {
                Err(SessionErrorCode::SessionNotFound.as_str())
            }
            Ok(SharedFileRead::Elsewhere) => Err(SessionErrorCode::NotSupported.as_str()),
            Err(_) => Err(SessionErrorCode::Busy.as_str()),
        }
    }
}

async fn read_published(
    state: &ProductRouteState,
    conversation: &ConversationId,
    file: &PublishedFile,
    offset: u64,
    max_bytes: usize,
) -> Bytes {
    let not_held = || Err(SessionErrorCode::AttachmentNotFound.as_str());
    let Some(store) = state
        .conversation
        .artifacts
        .as_ref()
        .and_then(|artifacts| artifacts.artifact_store())
    else {
        return not_held();
    };
    match store
        .read_published(conversation.clone(), file.clone(), offset, max_bytes)
        .await
    {
        Ok(bytes) => Ok(bytes),
        Err(ArtifactStoreError::NotFound) => not_held(),
        Err(_) => Err(SessionErrorCode::Busy.as_str()),
    }
}

fn port_error_code(error: &nessa_chat_ports::ChatPortError) -> SessionErrorCode {
    use nessa_chat_ports::ChatPortError;
    match error {
        ChatPortError::NotFound | ChatPortError::ArtifactNotFound | ChatPortError::Unauthorized => {
            SessionErrorCode::SessionNotFound
        }
        ChatPortError::Deleted => SessionErrorCode::SessionDeleted,
        ChatPortError::InvalidInput => SessionErrorCode::InvalidRequest,
        ChatPortError::MethodUnavailable => SessionErrorCode::NotSupported,
        _ => SessionErrorCode::Busy,
    }
}

fn read_error_code(error: HeldReadError) -> SessionErrorCode {
    match error {
        HeldReadError::InvalidRequest => SessionErrorCode::InvalidRequest,
        HeldReadError::ConversationNotFound => SessionErrorCode::SessionNotFound,
        HeldReadError::ConversationDeleted => SessionErrorCode::SessionDeleted,
        HeldReadError::OwnershipUnavailable => SessionErrorCode::Busy,
        HeldReadError::NotHeld => SessionErrorCode::AttachmentNotFound,
        HeldReadError::Busy => SessionErrorCode::Busy,
        HeldReadError::Unavailable => SessionErrorCode::AttachmentUnavailable,
    }
}
