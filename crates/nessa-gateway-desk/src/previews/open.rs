use std::num::NonZeroU16;
use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_desk::methods::PreviewsOpen;
use nessa_contract_desk::methods::PreviewsOpenError;
use nessa_contract_desk::shapes::{PreviewOpenResult, PreviewsOpenParams};
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
use nessa_product_values::SharedRefusal;
use nessa_session_view::domain::ConversationId;

use super::{NoPreview, Previews};

pub struct PreviewArea(Arc<Previews>);

impl PreviewArea {
    pub fn new(previews: Arc<Previews>) -> Arc<Self> {
        Arc::new(Self(previews))
    }

    pub fn routes(self: &Arc<Self>) -> Routes {
        Routes::new().on::<PreviewsOpen, _>(self)
    }
}

#[async_trait]
impl Handle<PreviewsOpen> for PreviewArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PreviewsOpenParams,
    ) -> Result<PreviewOpenResult, Refused<PreviewsOpenError>> {
        let port = u16::try_from(params.port).ok().and_then(NonZeroU16::new);
        let conversation = ConversationId::new(&params.session_id).ok();
        let (Some(conversation), Some(port)) = (conversation, port) else {
            return Err(Refused::Shared(SharedRefusal::InvalidRequest));
        };
        let ticket = self
            .0
            .open(caller.standing(), conversation, port)
            .await
            .map_err(|why| {
                Refused::Because(match why {
                    NoPreview::NoWorker => PreviewsOpenError::PreviewUnavailable,
                    NoPreview::NoService => PreviewsOpenError::PreviewServiceUnavailable,
                    NoPreview::TooMany => PreviewsOpenError::PreviewLimit,
                })
            })?;
        Ok(PreviewOpenResult {
            ticket: ticket.to_string(),
        })
    }
}
