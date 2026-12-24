use std::sync::{Mutex, PoisonError};

use async_trait::async_trait;
use nessa_contract_sessions::shapes::{
    SessionsGetRecordsHeadResult, SessionsGetWebhookCursorResult, SessionsResetWebhookCursorResult,
};
use nessa_gateway_frame::Caller;
use nessa_product_values::shapes::RecordScope;
use uuid::Uuid;

use crate::webhook_places::{Followed, NotPlaced, WebhookPlaces};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlaceAsked {
    Place(Followed, bool),
    StartOver(Followed, Uuid),
}

#[derive(Debug, Default)]
pub struct StandInPlaces {
    refuses: Option<NotPlaced>,
    asked: Mutex<Vec<PlaceAsked>>,
}

fn scope(chat: &str) -> RecordScope {
    RecordScope {
        receiver: "receiver".to_owned(),
        origin: "origin".to_owned(),
        stream: chat.to_owned(),
        incarnation: "incarnation".to_owned(),
        schema: "schema".to_owned(),
        access_epoch: "epoch-1".to_owned(),
    }
}

impl StandInPlaces {
    pub fn refusing(why: NotPlaced) -> Self {
        Self {
            refuses: Some(why),
            ..Self::default()
        }
    }

    pub fn asked(&self) -> Vec<PlaceAsked> {
        let asked = self.asked.lock();
        asked.unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn ask(&self, asked: PlaceAsked) -> Result<(), NotPlaced> {
        let kept = self.asked.lock();
        kept.unwrap_or_else(PoisonError::into_inner).push(asked);
        self.refuses.map_or(Ok(()), Err)
    }
}

#[async_trait]
impl WebhookPlaces for StandInPlaces {
    async fn place(
        &self,
        _: &Caller,
        of: Followed,
        with_newest: bool,
    ) -> Result<SessionsGetWebhookCursorResult, NotPlaced> {
        let scope = || scope(&of.chat.to_string());
        self.ask(PlaceAsked::Place(of.clone(), with_newest))?;
        Ok(SessionsGetWebhookCursorResult {
            scope: scope(),
            position: "3".to_owned(),
            reset_required: false,
            request_id: None,
            observed_source_head: with_newest.then(|| SessionsGetRecordsHeadResult {
                scope: scope(),
                head: "9".to_owned(),
            }),
        })
    }

    async fn start_over(
        &self,
        _: &Caller,
        of: Followed,
        request: Uuid,
    ) -> Result<SessionsResetWebhookCursorResult, NotPlaced> {
        let scope = scope(&of.chat.to_string());
        self.ask(PlaceAsked::StartOver(of, request))?;
        Ok(SessionsResetWebhookCursorResult {
            request_id: request.to_string(),
            receipt_id: Uuid::nil().to_string(),
            scope,
            position: "0".to_owned(),
            applied_at_ms: 7,
        })
    }
}
