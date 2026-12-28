use crate::conversation::application::ConversationService;
use crate::guest_bridge::application::{HeldLink as BridgeLink, HeldLinks};
use nessa_auth::{application::org_link::OrgLink, application::org_link::OrgLinks};
use nessa_auth::{application::ports::AccessError, application::ports::PortFuture};

pub struct ServiceLinks<'a>(pub &'a ConversationService);

impl HeldLinks for ServiceLinks<'_> {
    fn held(&self) -> PortFuture<'_, Option<BridgeLink>, AccessError> {
        Box::pin(async move {
            self.0
                .held_org_link()
                .await
                .map(|held| {
                    held.map(|held| BridgeLink {
                        link: held.link,
                        linked_by: held.linked_by,
                    })
                })
                .map_err(|_| AccessError::Unavailable)
        })
    }
}

impl OrgLinks for ServiceLinks<'_> {
    fn current(&self) -> PortFuture<'_, Option<OrgLink>, AccessError> {
        Box::pin(async move {
            self.0
                .org_link()
                .await
                .map_err(|_| AccessError::Unavailable)
        })
    }
}
