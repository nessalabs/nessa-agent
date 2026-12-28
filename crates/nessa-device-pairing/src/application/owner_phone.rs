use super::recurrence::phase_kind;
use super::{Approval, FreshStage, OwnerError, PairingOwner};
use nessa_auth_pairing::{
    application::pairing::OwnerPhoneOriginalReceipt, application::pairing::OwnerPhoneStore,
    application::pairing::PairingStoreError, application::pairing::VerifiedOwnerPhoneDeviceProof,
    domain::pairing::ConsentClass, domain::pairing::ConsentIntent,
    domain::pairing::ConsentIntentId, domain::pairing::InvitationId,
    domain::pairing::OwnerPhoneRequestId, domain::pairing::OwnerPhoneSource,
    domain::pairing::PairingError, domain::pairing::PairingRecord,
};
use nessa_auth_ports::application::session::AuthenticatedSession;
use nessa_routing_core::pairing::{plan_owner_phone_stage, OwnerPhoneStagePlan};
use std::net::SocketAddr;

pub struct FreshOwnerPhone {
    pub invitation: InvitationId,
    pub consent: ConsentIntentId,
}

impl PairingOwner<'_> {
    pub async fn authorize_and_activate_phone(
        &self,
        session: &AuthenticatedSession,
        originals: &dyn OwnerPhoneStore,
        proof: &VerifiedOwnerPhoneDeviceProof,
        mut mint: impl FnMut() -> Result<(FreshOwnerPhone, FreshStage), OwnerError>,
        endpoint: Option<(SocketAddr, [u8; 44])>,
    ) -> Result<Approval, OwnerError> {
        let (approved, staged) = self
            .authorize_phone(session, originals, proof, &mut mint, endpoint)
            .await?;
        let current = self.expire(approved.id()).await?;
        let stage = match plan_owner_phone_stage(phase_kind(current.phase()), staged.is_some()) {
            OwnerPhoneStagePlan::ReuseStaged => staged,
            OwnerPhoneStagePlan::MintStage => Some(mint()?.1),
            OwnerPhoneStagePlan::NoStageNeeded => None,
        };
        self.activate_approved(session, current, stage).await
    }
    pub async fn phone_status(
        &self,
        session: &AuthenticatedSession,
        originals: &dyn OwnerPhoneStore,
        source: &OwnerPhoneSource,
        request: OwnerPhoneRequestId,
        digest: &[u8; 32],
    ) -> Result<OwnerPhoneOriginalReceipt, OwnerError> {
        let prior = originals
            .find_owner_phone_original(source, request)
            .map_err(OwnerError::Enrollment)?;
        let admission = self
            .authorization
            .execute(session, prior.record().intent(), self.gateway)
            .await
            .map_err(OwnerError::Authorization)?;
        let receipt = originals
            .read_owner_phone_original(prior.original(), &admission, self.clock)
            .map_err(OwnerError::Enrollment)?;
        if receipt.digest() != digest {
            return Err(OwnerError::Domain(PairingError::Conflict));
        }
        Ok(receipt)
    }

    pub async fn authorize_phone(
        &self,
        session: &AuthenticatedSession,
        originals: &dyn OwnerPhoneStore,
        proof: &VerifiedOwnerPhoneDeviceProof,
        mint: &mut impl FnMut() -> Result<(FreshOwnerPhone, FreshStage), OwnerError>,
        endpoint: Option<(SocketAddr, [u8; 44])>,
    ) -> Result<(PairingRecord, Option<FreshStage>), OwnerError> {
        let request = proof.request();
        let mut race_failure = None;
        let mut staged = None;
        loop {
            let initial = match originals.find_owner_phone_original(request.source(), request.id())
            {
                Ok(prior) => {
                    if prior.original() != request || prior.digest() != proof.digest() {
                        return Err(OwnerError::Domain(PairingError::Conflict));
                    }
                    prior.record().clone()
                }
                Err(PairingStoreError::NotFound) if race_failure.is_none() => {
                    if endpoint != Some((request.endpoint(), *request.gateway_pin())) {
                        return Err(OwnerError::Domain(PairingError::Conflict));
                    }
                    let (fresh, stage) = mint()?;
                    staged = Some(stage);
                    let source = request.source();
                    let intent = ConsentIntent::new(
                        fresh.consent,
                        1,
                        source.audience().clone(),
                        source.owner().clone(),
                        source.membership().clone(),
                        self.gateway.clone(),
                        ConsentClass::OwnerPhoneReadWrite,
                    )
                    .map_err(OwnerError::Domain)?;
                    PairingRecord::new_owner_phone(
                        fresh.invitation,
                        intent,
                        self.clock.unix_milliseconds(),
                        self.policy,
                    )
                    .map_err(OwnerError::Domain)?
                }
                Err(PairingStoreError::NotFound) => {
                    return Err(OwnerError::Enrollment(
                        race_failure.unwrap_or(PairingStoreError::NotFound),
                    ))
                }
                Err(error) => return Err(OwnerError::Enrollment(error)),
            };
            let admission = self
                .authorization
                .execute(session, initial.intent(), self.gateway)
                .await
                .map_err(OwnerError::Authorization)?;
            match originals
                .authorize_owner_phone(&initial, proof, &admission, self.clock)
                .await
            {
                Ok(record) => return Ok((record, staged)),
                Err(
                    error @ (PairingStoreError::Domain(PairingError::Conflict)
                    | PairingStoreError::StaleRevision),
                ) if race_failure.is_none() => race_failure = Some(error),
                Err(error) => return Err(OwnerError::Enrollment(error)),
            }
        }
    }
}
