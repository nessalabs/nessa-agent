use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth_ports::application::ports::{AccessReader, Clock};
use nessa_conversation::application::RulePrincipal;
use nessa_gateway_frame::Caller;
use nessa_product_values::SharedRefusal;
use nessa_session_view::domain::ConversationApprovalMode;

use crate::door::Shut;

#[async_trait]
pub trait PhoneDoor: Send + Sync {
    async fn may_start_in(
        &self,
        caller: &Caller,
        asked: Option<ConversationApprovalMode>,
        otherwise: ConversationApprovalMode,
    ) -> Result<(), Shut>;

    async fn may_link_files(&self, caller: &Caller, files: usize) -> Result<(), Shut>;

    async fn may_remember(&self, caller: &Caller) -> Result<(), Shut>;
}

pub struct Standings {
    pub access: Arc<dyn AccessReader>,
    pub clock: Arc<dyn Clock>,
}

impl Standings {
    pub(crate) async fn of(&self, caller: &Caller) -> Result<RulePrincipal, SharedRefusal> {
        RulePrincipal::current(self.access.as_ref(), self.clock.as_ref(), caller.session())
            .await
            .map_err(|error| {
                if error.is_momentary() {
                    SharedRefusal::Unavailable
                } else {
                    SharedRefusal::NotSignedIn
                }
            })
    }
}
