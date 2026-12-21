use super::conversation::{caller, conversation_failure, requested_agent};
use super::socket::{failure, success};
use super::state::ProductRouteState;
use crate::conversation::application::{AppArtifactSave, ConversationError, RequestedConversation};
use crate::conversation::domain::{ChannelId, Conversation};
use nessa_auth::application::session::ScopedAppSession;
use nessa_protocol::conversation::domain::{ConversationApprovalMode, ConversationId};
use nessa_protocol::product::generated::{ArtifactSaveParams, ArtifactSaveResult};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use sha2::{Digest, Sha256};

const MAX_REQUEST_ID_BYTES: usize = Conversation::MAX_CREATOR_CONTEXT_BYTES;

pub(super) async fn save(
    state: &ProductRouteState,
    app_session: &ScopedAppSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Some(service) = state.conversation.service.as_ref() else {
        return failure(&frame.id, "unavailable");
    };
    let Ok(params) = serde_json::from_value::<ArtifactSaveParams>(frame.params.clone()) else {
        return failure(&frame.id, "invalid_request");
    };
    if params.request_id.is_empty() || params.request_id.len() > MAX_REQUEST_ID_BYTES {
        return failure(&frame.id, "invalid_request");
    }
    let app = app_session.app_identity();
    let save = AppArtifactSave {
        app: app_session.binding().app().clone(),
        person: app_session.binding().person().clone(),
        name: params.name.clone(),
        media_type: params.media_type.clone(),
        content: params.content.clone().into_bytes(),
    };
    if save.checked().is_err() {
        return failure(&frame.id, "invalid_request");
    }
    let work = async {
        let channel = (params.project_id.as_str() != ChannelId::DEFAULT)
            .then(|| ChannelId::new(&params.project_id))
            .transpose()
            .map_err(|_| ConversationError::InvalidInput)?;
        let context = app.context();
        let id = save_chat(
            context.organization_id().as_str(),
            context.principal_id().as_str(),
            &params.request_id,
        )?;
        let chat_caller = caller(app, chat_action(&id));
        let default_mode = service
            .creation_default_mode(&chat_caller, channel.as_ref())
            .await?;
        super::owner_phone::admit_creation(
            state,
            app,
            Some(ConversationApprovalMode::Auto.as_str()),
            default_mode.as_str(),
        )
        .await
        .map_err(|_| ConversationError::NotFound)?;
        let store = service.commands().ok_or(ConversationError::Unavailable)?;
        service
            .create_command(
                store,
                id.clone(),
                chat_caller,
                RequestedConversation {
                    agent: requested_agent(None),
                    model: None,
                    approval_mode: Some(ConversationApprovalMode::Auto),
                    environment: None,
                    channel,
                    fork: false,
                },
            )
            .await
            .map_err(|_| ConversationError::Unavailable)?;
        let written = service
            .save_for_app(id.clone(), caller(app, params.request_id.clone()), save)
            .await?;
        Ok::<_, ConversationError>((id, written))
    };
    match service
        .while_unfenced(&caller(app, frame.id.clone()), work)
        .await
    {
        Ok(Ok((id, written))) => success(
            &frame.id,
            &ArtifactSaveResult {
                request_id: params.request_id,
                conversation_id: id.to_string(),
                artifact_id: written.recorded.id.to_string(),
                version: u64::from(written.recorded.version),
            },
        ),
        Ok(Err(error)) | Err(error) => conversation_failure(&frame.id, error),
    }
}

fn save_chat(
    organization: &str,
    app: &str,
    request_id: &str,
) -> Result<ConversationId, ConversationError> {
    let digest =
        Sha256::digest(format!("artifact.save\n{organization}\n{app}\n{request_id}").as_bytes());
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    ConversationId::new(&uuid::Uuid::from_bytes(bytes).to_string())
        .map_err(|_| ConversationError::Unavailable)
}

fn chat_action(chat: &ConversationId) -> String {
    format!("artifact-save-chat-{chat}")
}

#[cfg(test)]
#[path = "../../tests/product/app_artifacts.rs"]
mod tests;
