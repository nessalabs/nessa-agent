pub mod application;
mod calls;
pub mod decision;
pub mod domain;
pub mod infrastructure;
mod key;
mod ports;
mod reads;

use nessa_product_values::SharedRefusal;
use std::sync::Arc;

use nessa_contract_sessions::methods::{
    VoiceCallTool, VoiceDeleteKey, VoiceEndCall, VoiceGetStatus, VoiceRenewCall, VoiceSetKey,
    VoiceStartCall,
};
use nessa_gateway_frame::{Caller, Refused, Routes};

use application::{AutoPickPause, VoiceCaller, VoiceCalls};

pub use ports::{CallDoor, DecisionsUnread, WaitingDecisions};

pub struct VoiceArea {
    pub calls: Option<Arc<VoiceCalls>>,
    pub door: Arc<dyn CallDoor>,
    pub decisions: Arc<dyn WaitingDecisions>,
    pub pause: Arc<dyn AutoPickPause>,
}

impl VoiceArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<VoiceGetStatus, _>(&area)
            .on::<VoiceSetKey, _>(&area)
            .on::<VoiceDeleteKey, _>(&area)
            .on::<VoiceStartCall, _>(&area)
            .on::<VoiceCallTool, _>(&area)
            .on::<VoiceRenewCall, _>(&area)
            .on::<VoiceEndCall, _>(&area)
    }

    fn calls<E>(&self) -> Result<&VoiceCalls, Refused<E>> {
        self.calls
            .as_deref()
            .ok_or(Refused::Shared(SharedRefusal::NotSupported))
    }
}

fn who(caller: &Caller) -> VoiceCaller {
    VoiceCaller {
        organization_id: caller.organization().as_str().to_owned(),
        principal_id: caller.principal().as_str().to_owned(),
        credential_id: caller.credential().as_str().to_owned(),
    }
}

#[cfg(test)]
mod tests;
