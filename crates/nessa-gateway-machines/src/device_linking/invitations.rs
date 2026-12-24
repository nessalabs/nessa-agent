use async_trait::async_trait;
use nessa_auth::application::pairing::OwnerDecision;
use nessa_auth::domain::pairing::{ConsentClass, DeviceKey, InvitationId};
use nessa_contract_machines::methods::{
    PairingApprove, PairingApproveError, PairingCancel, PairingCancelError, PairingCreate,
    PairingCreateError, PairingDeny, PairingDenyError, PairingPending, PairingPendingError,
    PairingStatus, PairingStatusError,
};
use nessa_contract_machines::shapes::{
    PairingActivationStop, PairingApproveParams, PairingApproveResult, PairingCreateParams,
    PairingCreateResult, PairingEnrollee, PairingInvitationParams, PairingOwnerStatus,
    PairingPendingResult,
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
impl Handle<PairingCreate> for DeviceLinkingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PairingCreateParams,
    ) -> Result<PairingCreateResult, Refused<PairingCreateError>> {
        let class = class_of(params.enrollee);
        let same_person = params.same_person.unwrap_or(false);
        let invited = self
            .pairing()?
            .create(caller.session(), class, same_person)
            .await
            .map_err(ByPairing)?;
        Ok(PairingCreateResult {
            code: invited.code.to_string(),
            status: owner_status(&invited.record),
        })
    }
}

#[async_trait]
impl Handle<PairingPending> for DeviceLinkingArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<PairingPendingResult, Refused<PairingPendingError>> {
        let records = self
            .pairing()?
            .pending(caller.session())
            .await
            .map_err(ByPairing)?;
        Ok(PairingPendingResult {
            complete: true,
            items: records.iter().map(owner_status).collect(),
        })
    }
}

#[async_trait]
impl Handle<PairingStatus> for DeviceLinkingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PairingInvitationParams,
    ) -> Result<PairingOwnerStatus, Refused<PairingStatusError>> {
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
impl Handle<PairingApprove> for DeviceLinkingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PairingApproveParams,
    ) -> Result<PairingApproveResult, Refused<PairingApproveError>> {
        let invitation = InvitationId::new(params.invitation_id);
        let device = DeviceKey::new(params.device_key);
        let approval = self
            .pairing()?
            .approve(caller.session(), invitation, device)
            .await
            .map_err(ByPairing)?;
        Ok(PairingApproveResult {
            status: owner_status(&approval.record),
            activation_stopped: approval.stopped.as_ref().map(stopped),
        })
    }
}

#[async_trait]
impl Handle<PairingDeny> for DeviceLinkingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PairingInvitationParams,
    ) -> Result<PairingOwnerStatus, Refused<PairingDenyError>> {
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
impl Handle<PairingCancel> for DeviceLinkingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PairingInvitationParams,
    ) -> Result<PairingOwnerStatus, Refused<PairingCancelError>> {
        let invitation = InvitationId::new(params.invitation_id);
        let cancelled = self
            .pairing()?
            .decide(caller.session(), invitation, OwnerDecision::Cancel)
            .await
            .map_err(ByPairing)?;
        Ok(owner_status(&cancelled))
    }
}
