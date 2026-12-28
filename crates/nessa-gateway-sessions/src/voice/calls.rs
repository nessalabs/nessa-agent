use async_trait::async_trait;
use nessa_contract_sessions::methods::{VoiceEndCall, VoiceRenewCall, VoiceStartCall};
use nessa_contract_sessions::methods::{
    VoiceEndCallError, VoiceRenewCallError, VoiceStartCallError,
};
use nessa_contract_sessions::shapes::{
    VoiceCall, VoiceCallLeaseParams, VoiceCallPlace, VoiceRenewCallResult, VoiceStartCallParams,
    VoiceTransport,
};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::shapes::EmptyResult;
use nessa_product_values::{Method, SharedRefusal};
use nessa_session_view::domain::ConversationId;

use super::application::VoiceError;
use super::decision::CallSetup;
use super::domain::{CallGrant, CallTransport};
use super::{who, DecisionsUnread, VoiceArea};
use crate::conversation_service::told;
use crate::door::{themselves, Shut};

type NotStarted = Refused<VoiceStartCallError>;

const UNAVAILABLE: NotStarted = Refused::Shared(SharedRefusal::Unavailable);

fn answer(grant: CallGrant, decisions: Option<(String, u64)>) -> VoiceCall {
    let (grant_id, lease_expires_at) = decisions.unzip();
    VoiceCall {
        transport: match grant.transport {
            CallTransport::WebRtc => VoiceTransport::Webrtc,
            CallTransport::Scripted => VoiceTransport::Scripted,
        },
        call_url: grant.call_url,
        client_secret: grant.client_secret,
        expires_at_ms: grant.expires_at_ms,
        model: grant.model,
        grant_id,
        lease_expires_at_ms: lease_expires_at,
    }
}

fn shut_out(shut: Shut) -> NotStarted {
    shut.among([
        VoiceStartCallError::SessionNotFound,
        VoiceStartCallError::SessionDeleted,
    ])
}

fn no_decisions(unread: DecisionsUnread) -> NotStarted {
    match unread {
        DecisionsUnread::NotConfigured => Refused::Shared(SharedRefusal::NotSupported),
        DecisionsUnread::NotFound => Refused::Because(VoiceStartCallError::SessionNotFound),
        DecisionsUnread::NotWaiting | DecisionsUnread::Unavailable => UNAVAILABLE,
    }
}

fn not_started(error: VoiceError) -> NotStarted {
    match error {
        VoiceError::VaultLocked => Refused::Because(VoiceStartCallError::VaultLocked),
        VoiceError::KeyMissing => Refused::Because(VoiceStartCallError::VoiceKeyMissing),
        VoiceError::KeyRejected => Refused::Because(VoiceStartCallError::VoiceKeyRejected),
        VoiceError::StorageUnavailable => Refused::Shared(SharedRefusal::Unavailable),
        VoiceError::AuditUnavailable => Refused::Unknown(VoiceStartCallError::AuditUnavailable),
        VoiceError::Unreachable | VoiceError::GrantUnknown => {
            Refused::Unknown(VoiceStartCallError::VoiceUnreachable)
        }
    }
}

fn grant_id<E>(params: VoiceCallLeaseParams) -> Result<String, Refused<E>> {
    match uuid::Uuid::parse_str(&params.grant_id) {
        Ok(_) => Ok(params.grant_id),
        Err(_) => Err(Refused::Shared(SharedRefusal::InvalidRequest)),
    }
}

impl VoiceArea {
    async fn what_waits(&self, caller: &Caller) -> Result<CallSetup, NotStarted> {
        let by = themselves(caller, caller.frame().to_owned());
        let waiting = self.decisions.waiting(&by).await.map_err(no_decisions)?;
        let mut readable = Vec::with_capacity(waiting.len());
        for decision in waiting {
            let chat = &decision.conversation_id;
            if self.door.may_read(caller, chat).await.is_ok() {
                readable.push(decision);
            }
        }
        Ok(CallSetup::decisions(&readable))
    }
}

#[async_trait]
impl Handle<VoiceStartCall> for VoiceArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: VoiceStartCallParams,
    ) -> Result<VoiceCall, NotStarted> {
        let calls = self.calls()?;
        match (params.session_id, params.place) {
            (Some(id), None) => {
                let chat = ConversationId::new(&id)
                    .map_err(|_| Refused::Shared(SharedRefusal::InvalidRequest))?;
                let admitted = self.door.may_call_about(caller, &chat).await;
                admitted.map_err(shut_out)?;
                let setup = if params.window_tools == Some(true) {
                    CallSetup::chat_in_window()
                } else {
                    CallSetup::chat()
                };
                let started = calls.start_call(who(caller), id, setup).await;
                Ok(answer(started.map_err(not_started)?, None))
            }
            (None, Some(VoiceCallPlace::Decisions)) => {
                let setup = self.what_waits(caller).await?;
                let started = calls.start_decisions_call(who(caller), setup).await;
                let (grant, id, lease_expires_at) = started.map_err(not_started)?;
                self.pause
                    .began(caller.organization(), caller.principal())
                    .await;
                Ok(answer(grant, Some((id, lease_expires_at))))
            }
            _ => Err(Refused::Shared(SharedRefusal::InvalidRequest)),
        }
    }
}

#[async_trait]
impl Handle<VoiceRenewCall> for VoiceArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: VoiceCallLeaseParams,
    ) -> Result<VoiceRenewCallResult, Refused<VoiceRenewCallError>> {
        let calls = self.calls()?;
        let renewed = calls.renew_decisions_call(&who(caller), &grant_id(params)?);
        renewed
            .map(|expires_at| VoiceRenewCallResult {
                expires_at_ms: expires_at,
            })
            .map_err(|_| Refused::Because(VoiceRenewCallError::VoiceGrantUnknown))
    }
}

#[async_trait]
impl Handle<VoiceEndCall> for VoiceArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: VoiceCallLeaseParams,
    ) -> Result<EmptyResult, Refused<VoiceEndCallError>> {
        let calls = self.calls()?;
        let ended = calls
            .end_decisions_call(&who(caller), &grant_id(params)?)
            .map_err(|_| Refused::Because(VoiceEndCallError::VoiceGrantUnknown))?;
        if let Some(at_ms) = ended.pause_ended_at_ms {
            let (organization, person) = (caller.organization(), caller.principal());
            let kept = self.pause.ended(organization, person, at_ms).await;
            kept.map_err(|error| {
                told(VoiceEndCall::NAME, &error);
                Refused::UnknownShared(SharedRefusal::Unavailable)
            })?;
            calls.confirm_pause_ended(organization, person, at_ms);
        }
        if ended.audit_failed {
            return Err(Refused::Unknown(VoiceEndCallError::AuditUnavailable));
        }
        Ok(EmptyResult {})
    }
}
