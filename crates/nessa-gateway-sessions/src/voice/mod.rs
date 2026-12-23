//! Voice chat: the realtime voice key the gateway keeps, and the short-lived
//! calls it mints for a window to talk to a conversation through.
//!
//! ```text
//! voice.status/saveKey/forgetKey ──▶ VoiceCalls ──▶ SecretStore (vault entry)
//!                                          └──▶ VoiceAudit (requested, then failure; no key)
//! voice.startCall ──▶ VoiceCalls ──▶ RealtimeProvider (OpenAI, or a scripted fake)
//! ```
//!
//! Arrows are calls. The window holds the call; the gateway holds the key
//! and fixes what every call is told and may call when it mints it. The
//! states are in `docs/design/voice-chat.md`.
pub mod application;
mod calls;
pub mod decision;
pub mod domain;
pub mod infrastructure;
mod key;
mod ports;
mod reads;

use std::sync::Arc;

use nessa_gateway_frame::{Caller, Refused, Routes};
use nessa_protocol::product::methods::{
    VoiceEndCall, VoiceForgetKey, VoiceRead, VoiceRenewCall, VoiceSaveKey, VoiceStartCall,
    VoiceStatus,
};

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
            .on::<VoiceStatus, _>(&area)
            .on::<VoiceSaveKey, _>(&area)
            .on::<VoiceForgetKey, _>(&area)
            .on::<VoiceStartCall, _>(&area)
            .on::<VoiceRead, _>(&area)
            .on::<VoiceRenewCall, _>(&area)
            .on::<VoiceEndCall, _>(&area)
    }

    fn calls<E>(&self, not_configured: E) -> Result<&VoiceCalls, Refused<E>> {
        self.calls
            .as_deref()
            .ok_or(Refused::Because(not_configured))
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
