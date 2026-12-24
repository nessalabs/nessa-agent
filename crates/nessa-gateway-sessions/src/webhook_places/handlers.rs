use async_trait::async_trait;
use nessa_auth::domain::CredentialId;
use nessa_contract_sessions::methods::{ConversationWebhookCursor, ConversationWebhookReset};
use nessa_contract_sessions::shapes::{
    ConversationWebhookCursorParams, ConversationWebhookResetParams,
};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::{Method, SharedRefusal};
use nessa_session_view::domain::ConversationId;
use uuid::Uuid;

use super::{Followed, NotPlaced, WebhookPlacesArea};

type Answer<M> = Result<<M as Method>::Answer, Refused<<M as Method>::Error>>;

fn invalid<E>() -> Refused<E> {
    Refused::Shared(SharedRefusal::InvalidRequest)
}

fn followed<E>(chat: &str, webhook: String) -> Result<Followed, Refused<E>> {
    Ok(Followed {
        chat: ConversationId::new(chat).map_err(|_| invalid())?,
        webhook: CredentialId::new(webhook).map_err(|_| invalid())?,
    })
}

fn asked<E>(request_id: &str) -> Result<Uuid, Refused<E>> {
    Uuid::parse_str(request_id)
        .ok()
        .filter(|id| id.to_string() == request_id)
        .ok_or_else(invalid)
}

#[async_trait]
impl Handle<ConversationWebhookCursor> for WebhookPlacesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationWebhookCursorParams,
    ) -> Answer<ConversationWebhookCursor> {
        let of = followed(&params.conversation_id, params.credential_id)?;
        let with_newest = params.include_source_head.unwrap_or(false);
        let place = self.places.place(caller, of, with_newest).await;
        place.map_err(NotPlaced::told)
    }
}

#[async_trait]
impl Handle<ConversationWebhookReset> for WebhookPlacesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationWebhookResetParams,
    ) -> Answer<ConversationWebhookReset> {
        let request = asked(&params.request_id)?;
        let of = followed(&params.conversation_id, params.credential_id)?;
        let started_over = self.places.start_over(caller, of, request).await;
        started_over.map_err(NotPlaced::told)
    }
}
