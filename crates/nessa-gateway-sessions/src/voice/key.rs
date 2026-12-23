use async_trait::async_trait;
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::{NoParams, SharedRefusal};

use nessa_contract_sessions::methods::{VoiceForgetKey, VoiceSaveKey, VoiceStatus};
use nessa_contract_sessions::methods::{VoiceForgetKeyError, VoiceSaveKeyError, VoiceStatusError};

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
impl Handle<VoiceStatus> for VoiceArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<nessa_contract_sessions::shapes::VoiceStatus, Refused<VoiceStatusError>> {
        let calls = self.calls(VoiceStatusError::VoiceNotConfigured)?;
        calls.status().map(answer).map_err(|error| {
            Refused::Because(match error {
                VoiceError::VaultLocked => VoiceStatusError::VaultLocked,
                _ => VoiceStatusError::VoiceStorageUnavailable,
            })
        })
    }
}

#[async_trait]
impl Handle<VoiceSaveKey> for VoiceArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: nessa_contract_sessions::shapes::VoiceSaveKeyParams,
    ) -> Result<nessa_contract_sessions::shapes::VoiceStatus, Refused<VoiceSaveKeyError>> {
        let calls = self.calls(VoiceSaveKeyError::VoiceNotConfigured)?;
        let key = VoiceKey::parse(params.key.as_bytes())
            .ok_or(Refused::Shared(SharedRefusal::InvalidRequest))?;
        let saved = calls.save_key(who(caller), key).await;
        saved.map(answer).map_err(|error| match error {
            VoiceError::VaultLocked => Refused::Because(VoiceSaveKeyError::VaultLocked),
            VoiceError::AuditUnavailable => {
                Refused::Unknown(VoiceSaveKeyError::VoiceAuditUnavailable)
            }
            _ => Refused::Unknown(VoiceSaveKeyError::VoiceStorageUnavailable),
        })
    }
}

#[async_trait]
impl Handle<VoiceForgetKey> for VoiceArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<nessa_contract_sessions::shapes::VoiceStatus, Refused<VoiceForgetKeyError>> {
        let calls = self.calls(VoiceForgetKeyError::VoiceNotConfigured)?;
        let forgotten = calls.forget_key(who(caller)).await;
        forgotten.map(answer).map_err(|error| match error {
            VoiceError::VaultLocked => Refused::Because(VoiceForgetKeyError::VaultLocked),
            VoiceError::AuditUnavailable => {
                Refused::Unknown(VoiceForgetKeyError::VoiceAuditUnavailable)
            }
            _ => Refused::Unknown(VoiceForgetKeyError::VoiceStorageUnavailable),
        })
    }
}
