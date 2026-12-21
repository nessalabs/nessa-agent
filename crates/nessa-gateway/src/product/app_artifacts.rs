use super::conversation::{caller, conversation_failure, requested_agent};
use super::socket::{failure, success};
use super::state::ProductRouteState;
use crate::conversation::application::{AppArtifactSave, ConversationError, RequestedConversation};
use crate::conversation::domain::ChannelId;
use nessa_auth::application::session::ScopedAppSession;
use nessa_protocol::conversation::domain::{ConversationApprovalMode, ConversationId};
use nessa_protocol::product::generated::{ArtifactSaveParams, ArtifactSaveResult};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};

pub(super) async fn save(
    state: &ProductRouteState,
    app_session: &ScopedAppSession,
    own_project: Option<&str>,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Some(service) = state.conversation.service.as_ref() else {
        return failure(&frame.id, "unavailable");
    };
    let Ok(params) = serde_json::from_value::<ArtifactSaveParams>(frame.params.clone()) else {
        return failure(&frame.id, "invalid_request");
    };
    if own_project != Some(params.project_id.as_str()) {
        return failure(&frame.id, "forbidden");
    }
    let app = app_session.app_identity();
    let work = async {
        let channel = (params.project_id.as_str() != ChannelId::DEFAULT)
            .then(|| ChannelId::new(&params.project_id))
            .transpose()
            .map_err(|_| ConversationError::InvalidInput)?;
        let id = ConversationId::new(&uuid::Uuid::new_v4().to_string())
            .map_err(|_| ConversationError::Unavailable)?;
        let chat_caller = caller(app, format!("artifact-save-chat-{}", params.request_id));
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
            .save_for_app(
                id.clone(),
                caller(app, params.request_id.clone()),
                AppArtifactSave {
                    app: app_session.binding().app().clone(),
                    person: app_session.binding().person().clone(),
                    name: params.name.clone(),
                    media_type: params.media_type.clone(),
                    content: params.content.clone().into_bytes(),
                },
            )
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
