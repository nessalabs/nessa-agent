use std::sync::Arc;

use nessa_auth_ports::application::ports::{AccessReader, Clock};
use nessa_conversation::application::RulePrincipal;
use nessa_gateway_frame::Caller;
use nessa_product_values::SharedRefusal;

pub struct Standings {
    pub access: Arc<dyn AccessReader>,
    pub clock: Arc<dyn Clock>,
}

impl Standings {
    pub(crate) async fn may_remember(&self, caller: &Caller) -> bool {
        matches!(self.of(caller).await, Ok(RulePrincipal::Owner))
    }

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
