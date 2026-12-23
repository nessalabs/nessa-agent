use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_desk::methods::ReferenceOpen;
use nessa_contract_desk::methods::ReferenceOpenError;
use nessa_contract_desk::shapes::{ReferenceOpenParams, ReferenceOpenResult};
use nessa_gateway_frame::{AdmittedAs, Caller, Handle, Refused, Routes};
use nessa_product_values::SharedRefusal;
use nessa_session_view::domain::ConversationId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MayNotSee {
    NoSuchChat,
    Unavailable,
}

#[async_trait]
pub trait SeesChats: Send + Sync {
    async fn may_see(&self, caller: &Caller, chat: &ConversationId) -> Result<(), MayNotSee>;
}

pub struct ReferencesArea(Arc<dyn SeesChats>);

impl ReferencesArea {
    pub fn new(chats: Arc<dyn SeesChats>) -> Arc<Self> {
        Arc::new(Self(chats))
    }

    pub fn routes(self: &Arc<Self>) -> Routes {
        Routes::new().on::<ReferenceOpen, _>(self)
    }
}

#[async_trait]
impl Handle<ReferenceOpen> for ReferencesArea {
    async fn handle(
        &self,
        caller: &Caller,
        ReferenceOpenParams {
            kind,
            conversation_id,
        }: ReferenceOpenParams,
    ) -> Result<ReferenceOpenResult, Refused<ReferenceOpenError>> {
        if !matches!(caller.admitted_as(), AdmittedAs::App { .. }) {
            return Err(Refused::Shared(SharedRefusal::NotAllowed));
        }
        let chat = ConversationId::new(&conversation_id)
            .map_err(|_| Refused::Shared(SharedRefusal::InvalidRequest))?;
        self.0
            .may_see(caller, &chat)
            .await
            .map_err(|why| match why {
                MayNotSee::NoSuchChat => Refused::Because(ReferenceOpenError::NotFound),
                MayNotSee::Unavailable => Refused::Shared(SharedRefusal::Unavailable),
            })?;
        Ok(ReferenceOpenResult {
            kind,
            conversation_id,
        })
    }
}
