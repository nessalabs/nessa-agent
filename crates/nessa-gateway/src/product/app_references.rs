use super::conversation::{caller, conversation_failure};
use super::socket::{failure, success};
use super::state::ProductRouteState;
use crate::conversation::application::ConversationError;
use nessa_auth::application::session::ScopedAppSession;
use nessa_protocol::conversation::domain::ConversationId;
use nessa_protocol::product::generated::{ReferenceOpenParams, ReferenceOpenResult};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};

pub(super) async fn open(
    state: &ProductRouteState,
    app_session: &ScopedAppSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Some(service) = state.conversation.service.as_ref() else {
        return failure(&frame.id, "unavailable");
    };
    let Ok(params) = serde_json::from_value::<ReferenceOpenParams>(frame.params.clone()) else {
        return failure(&frame.id, "invalid_request");
    };
    let Ok(chat) = ConversationId::new(&params.conversation_id) else {
        return failure(&frame.id, "invalid_request");
    };
    let app = app_session.app_identity();
    match service
        .authorize_events(&chat, &caller(app, "reference-open".into()))
        .await
    {
        Ok(()) => success(
            &frame.id,
            &ReferenceOpenResult {
                kind: params.kind,
                conversation_id: params.conversation_id,
            },
        ),
        Err(ConversationError::NotFound | ConversationError::Deleted) => {
            failure(&frame.id, "not_found")
        }
        Err(error) => conversation_failure(&frame.id, error),
    }
}
