use async_trait::async_trait;
use nessa_auth_pairing::application::pairing::OwnerDecision;
use nessa_auth_pairing::{
    domain::pairing::ConsentClass, domain::pairing::DeviceKey, domain::pairing::InvitationId,
};
use nessa_contract_machines::methods::{
    PairingsApprove, PairingsApproveError, PairingsCancel, PairingsCancelError, PairingsCreate,
    PairingsCreateError, PairingsDeny, PairingsDenyError, PairingsGet, PairingsGetError,
    PairingsList, PairingsListError,
};
use nessa_contract_machines::shapes::{
    PairingActivationStop, PairingEnrollee, PairingInvitationParams, PairingOwnerStatus,
    PairingsApproveParams, PairingsApproveResult, PairingsCreateParams, PairingsCreateResult,
    PairingsListResult,
};
use nessa_device_pairing::application::ActivationError;
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_codecs::owner_pairing::owner_status;
use nessa_product_values::NoParams;

use super::refusals::ByPairing;
use super::DeviceLinkingArea;

pub(super) fn stopped(why: &ActivationError) -> PairingActivationStop {
    if why.retryable() {
        PairingActivationStop::Retryable
    } else {
        PairingActivationStop::Permanent
    }
}

fn class_of(enrollee: Option<PairingEnrollee>) -> ConsentClass {
    match enrollee {
        None | Some(PairingEnrollee::Device) => ConsentClass::DeviceRead,
        Some(PairingEnrollee::OwnerPhone) => ConsentClass::OwnerPhoneReadWrite,
        Some(PairingEnrollee::Gateway) => ConsentClass::PeerRead,
    }
}

#[async_trait]
impl Handle<PairingsCreate> for DeviceLinkingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PairingsCreateParams,
    ) -> Result<PairingsCreateResult, Refused<PairingsCreateError>> {
        let class = class_of(params.enrollee);
        let same_person = params.same_person.unwrap_or(false);
        let invited = self
            .pairing()?
            .create(caller.session(), class, same_person)
            .await
            .map_err(ByPairing)?;
        Ok(PairingsCreateResult {
            code: invited.code.to_string(),
            status: owner_status(&invited.record),
        })
    }
}

#[async_trait]
impl Handle<PairingsList> for DeviceLinkingArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<PairingsListResult, Refused<PairingsListError>> {
        let records = self
            .pairing()?
            .pending(caller.session())
            .await
            .map_err(ByPairing)?;
        Ok(PairingsListResult {
            complete: true,
            items: records.iter().map(owner_status).collect(),
        })
    }
}

#[async_trait]
impl Handle<PairingsGet> for DeviceLinkingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PairingInvitationParams,
    ) -> Result<PairingOwnerStatus, Refused<PairingsGetError>> {
        let invitation = InvitationId::new(params.invitation_id);
        let record = self
            .pairing()?
            .status(caller.session(), invitation)
            .await
            .map_err(ByPairing)?;
        Ok(owner_status(&record))
    }
}

#[async_trait]
impl Handle<PairingsApprove> for DeviceLinkingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PairingsApproveParams,
    ) -> Result<PairingsApproveResult, Refused<PairingsApproveError>> {
        let invitation = InvitationId::new(params.invitation_id);
        let device = DeviceKey::new(params.device_key);
        let approval = self
            .pairing()?
            .approve(caller.session(), invitation, device)
            .await
            .map_err(ByPairing)?;
        Ok(PairingsApproveResult {
            status: owner_status(&approval.record),
            activation_stopped: approval.stopped.as_ref().map(stopped),
        })
    }
}

#[async_trait]
impl Handle<PairingsDeny> for DeviceLinkingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PairingInvitationParams,
    ) -> Result<PairingOwnerStatus, Refused<PairingsDenyError>> {
        let invitation = InvitationId::new(params.invitation_id);
        let denied = self
            .pairing()?
            .decide(caller.session(), invitation, OwnerDecision::Deny)
            .await
            .map_err(ByPairing)?;
        Ok(owner_status(&denied))
    }
}

#[async_trait]
impl Handle<PairingsCancel> for DeviceLinkingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PairingInvitationParams,
    ) -> Result<PairingOwnerStatus, Refused<PairingsCancelError>> {
        let invitation = InvitationId::new(params.invitation_id);
        let cancelled = self
            .pairing()?
            .decide(caller.session(), invitation, OwnerDecision::Cancel)
            .await
            .map_err(ByPairing)?;
        Ok(owner_status(&cancelled))
    }
}
