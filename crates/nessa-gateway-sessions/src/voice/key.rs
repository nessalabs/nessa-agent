use async_trait::async_trait;
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::{NoParams, SharedRefusal};

use nessa_contract_sessions::methods::{VoiceDeleteKey, VoiceGetStatus, VoiceSetKey};
use nessa_contract_sessions::methods::{
    VoiceDeleteKeyError, VoiceGetStatusError, VoiceSetKeyError,
};

use super::application::{VoiceError, VoiceStatus as Kept};
use super::domain::VoiceKey;
use super::{who, VoiceArea};

fn answer(kept: Kept) -> nessa_contract_sessions::shapes::VoiceStatus {
    nessa_contract_sessions::shapes::VoiceStatus {
        key_saved: kept.key_saved,
        model: kept.model.to_owned(),
    }
}

#[async_trait]
impl Handle<VoiceGetStatus> for VoiceArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<nessa_contract_sessions::shapes::VoiceStatus, Refused<VoiceGetStatusError>> {
        let calls = self.calls(VoiceGetStatusError::NotSupported)?;
        calls.status().map(answer).map_err(|error| {
            Refused::Because(match error {
                VoiceError::VaultLocked => VoiceGetStatusError::VaultLocked,
                _ => VoiceGetStatusError::Unavailable,
            })
        })
    }
}

#[async_trait]
impl Handle<VoiceSetKey> for VoiceArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: nessa_contract_sessions::shapes::VoiceSetKeyParams,
    ) -> Result<nessa_contract_sessions::shapes::VoiceStatus, Refused<VoiceSetKeyError>> {
        let calls = self.calls(VoiceSetKeyError::NotSupported)?;
        let key = VoiceKey::parse(params.key.as_bytes())
            .ok_or(Refused::Shared(SharedRefusal::InvalidRequest))?;
        let saved = calls.save_key(who(caller), key).await;
        saved.map(answer).map_err(|error| match error {
            VoiceError::VaultLocked => Refused::Because(VoiceSetKeyError::VaultLocked),
            VoiceError::AuditUnavailable => Refused::Unknown(VoiceSetKeyError::AuditUnavailable),
            _ => Refused::Unknown(VoiceSetKeyError::Unavailable),
        })
    }
}

#[async_trait]
impl Handle<VoiceDeleteKey> for VoiceArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<nessa_contract_sessions::shapes::VoiceStatus, Refused<VoiceDeleteKeyError>> {
        let calls = self.calls(VoiceDeleteKeyError::NotSupported)?;
        let forgotten = calls.forget_key(who(caller)).await;
        forgotten.map(answer).map_err(|error| match error {
            VoiceError::VaultLocked => Refused::Because(VoiceDeleteKeyError::VaultLocked),
            VoiceError::AuditUnavailable => Refused::Unknown(VoiceDeleteKeyError::AuditUnavailable),
            _ => Refused::Unknown(VoiceDeleteKeyError::Unavailable),
        })
    }
}
