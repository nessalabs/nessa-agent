mod handlers;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth_ports::domain::CredentialId;
use nessa_contract_sessions::methods::{SessionsGetWebhookCursor, SessionsResetWebhookCursor};
use nessa_contract_sessions::shapes::{
    SessionsGetWebhookCursorResult, SessionsResetWebhookCursorResult,
};
use nessa_gateway_frame::{Caller, Refused, Routes};
use nessa_product_values::{Applied, ReadBack};
use nessa_session_view::domain::ConversationId;
use uuid::Uuid;

use crate::door::{NotOpened, Shut};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotPlaced {
    pub why: Shut,
    pub applied: Applied,
}

impl From<Shut> for NotPlaced {
    fn from(why: Shut) -> Self {
        Self {
            why,
            applied: Applied::No,
        }
    }
}

impl NotPlaced {
    pub(crate) fn told<E: ReadBack>(self) -> Refused<E> {
        match (self.applied, NotOpened::Shut(self.why).told()) {
            (Applied::Unknown, Refused::Because(own)) => Refused::Unknown(own),
            (Applied::Unknown, Refused::Shared(shared)) => Refused::UnknownShared(shared),
            (_, refused) => refused,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Followed {
    pub webhook: CredentialId,
    pub chat: ConversationId,
}

#[async_trait]
pub trait WebhookPlaces: Send + Sync {
    async fn place(
        &self,
        caller: &Caller,
        of: Followed,
        with_newest: bool,
    ) -> Result<SessionsGetWebhookCursorResult, NotPlaced>;

    async fn start_over(
        &self,
        caller: &Caller,
        of: Followed,
        request: Uuid,
    ) -> Result<SessionsResetWebhookCursorResult, NotPlaced>;
}

pub struct WebhookPlacesArea {
    pub places: Arc<dyn WebhookPlaces>,
}

impl WebhookPlacesArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<SessionsGetWebhookCursor, _>(&area)
            .on::<SessionsResetWebhookCursor, _>(&area)
    }
}
