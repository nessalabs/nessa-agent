use super::{
    artifact_comments::artifact,
    conversation::conversation_id,
    read_access::library_reader,
    socket::{failure, success},
    state::ProductRouteState,
};
use crate::conversation::application::error_code;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_protocol::product::generated::{ArtifactOpenedParams, ArtifactOpenedResult};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    if let Err(code) = library_reader(state, session).await {
        return failure(&frame.id, code);
    }
    let Some(service) = state.conversation.service.as_ref() else {
        return failure(&frame.id, "conversations_not_configured");
    };
    let Ok(params) = serde_json::from_value::<ArtifactOpenedParams>(frame.params) else {
        return failure(&frame.id, "invalid_request");
    };
    let caller = super::conversation::caller(session, frame.id.clone());
    let answer = match (
        conversation_id(&params.conversation_id),
        artifact(&params.artifact_id),
    ) {
        (Ok(id), Ok(artifact)) => service.artifact_opened(&caller, &id, &artifact).await,
        (Err(error), _) | (_, Err(error)) => Err(error),
    };
    match answer {
        Ok(marked) => success(&frame.id, &ArtifactOpenedResult { marked }),
        Err(error) => failure(&frame.id, error_code(&error).as_str()),
    }
}
