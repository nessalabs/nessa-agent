use std::net::SocketAddr;

use async_trait::async_trait;
use nessa_auth_pairing::{domain::pairing::OwnerPhoneRequestId, domain::pairing::OwnerPhoneSource};
use nessa_auth_ports::{domain::AuthContext, domain::Resource};
use nessa_contract_machines::methods::{
    PhonesAuthorize, PhonesAuthorizeError, PhonesGetAuthorization, PhonesGetAuthorizationError,
    PhonesGetEndpoint, PhonesGetEndpointError,
};
use nessa_contract_machines::shapes::{
    PhoneAuthorizationStatus, PhoneDiscovery, PhonesAuthorizeParams, PhonesGetAuthorizationParams,
    PhonesGetEndpointParams,
};
use nessa_device_pairing::infrastructure::PhoneAuthorization;
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_codecs::owner_pairing::owner_status;
use nessa_product_codecs::owner_phone::{self, PhoneDtoError};
use nessa_product_values::SharedRefusal;

use super::invitations::stopped;
use super::refusals::{may_have_authorized, ByPairing};
use super::DeviceLinkingArea;

fn unreadable<E>(_: PhoneDtoError) -> Refused<E> {
    Refused::Shared(SharedRefusal::InvalidRequest)
}

#[async_trait]
impl Handle<PhonesGetEndpoint> for DeviceLinkingArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: PhonesGetEndpointParams,
    ) -> Result<PhoneDiscovery, Refused<PhonesGetEndpointError>> {
        let unavailable = Refused::Shared(SharedRefusal::Unavailable);
        let Some((endpoint, pin)) = self.pairing()?.native_endpoint() else {
            return Err(unavailable);
        };
        discovery(caller.session().context(), &self.gateway, endpoint, pin).map_err(|_| unavailable)
    }
}

#[async_trait]
impl Handle<PhonesAuthorize> for DeviceLinkingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PhonesAuthorizeParams,
    ) -> Result<PhoneAuthorizationStatus, Refused<PhonesAuthorizeError>> {
        let pairing = self.pairing()?;
        let source = source(caller.session().context(), &self.gateway)
            .map_err(|_| Refused::Shared(SharedRefusal::Unavailable))?;
        let request = owner_phone::request(params.original).map_err(unreadable)?;
        let signature = owner_phone::octets::<64>(&params.signature).map_err(unreadable)?;
        if request.source() != &source {
            return Err(Refused::Shared(SharedRefusal::NotAllowed));
        }
        let authorized = pairing
            .authorize_phone(caller.session(), request, signature)
            .await
            .map_err(may_have_authorized)?;
        told(authorized).map_err(|_| Refused::UnknownShared(SharedRefusal::Unavailable))
    }
}

#[async_trait]
impl Handle<PhonesGetAuthorization> for DeviceLinkingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PhonesGetAuthorizationParams,
    ) -> Result<PhoneAuthorizationStatus, Refused<PhonesGetAuthorizationError>> {
        let pairing = self.pairing()?;
        let unavailable = |_| Refused::Shared(SharedRefusal::Unavailable);
        let source = source(caller.session().context(), &self.gateway).map_err(unavailable)?;
        let request = owner_phone::octets::<16>(&params.of_request_id).map_err(unreadable)?;
        let request = OwnerPhoneRequestId::new(request)
            .map_err(|_| Refused::Shared(SharedRefusal::InvalidRequest))?;
        let digest = owner_phone::octets::<32>(&params.original_digest).map_err(unreadable)?;
        let found = pairing
            .phone_status(caller.session(), source, request, digest)
            .await
            .map_err(ByPairing)?;
        told(found).map_err(unavailable)
    }
}

fn source(context: &AuthContext, gateway: &Resource) -> Result<OwnerPhoneSource, PhoneDtoError> {
    if context.organization_id() != gateway.organization_id() {
        return Err(PhoneDtoError::Source);
    }
    OwnerPhoneSource::new(
        context.principal_id().clone(),
        context.membership_id().clone(),
        context.audience_id().clone(),
        context.credential_id().clone(),
        gateway.clone(),
    )
    .map_err(|_| PhoneDtoError::Source)
}

fn discovery(
    context: &AuthContext,
    gateway: &Resource,
    endpoint: SocketAddr,
    pin: [u8; 44],
) -> Result<PhoneDiscovery, PhoneDtoError> {
    owner_phone::discovery(&source(context, gateway)?, endpoint, pin)
}

fn told(value: PhoneAuthorization) -> Result<PhoneAuthorizationStatus, PhoneDtoError> {
    let mut record = owner_status(value.original.record());
    if let (Some(receiver), Some(epoch)) = (record.receiver.as_mut(), value.access_epoch) {
        receiver.access_epoch = epoch;
    }
    let digest = value.original.digest();
    Ok(PhoneAuthorizationStatus {
        original: owner_phone::original(value.original.original())?,
        original_digest: digest.iter().map(|byte| u64::from(*byte)).collect(),
        invitation_id: record.invitation_id,
        consent_id: record.consent_id,
        generation: record.generation,
        created_at_ms: record.created_at_ms,
        expires_at_ms: record.expires_at_ms,
        phase: record.phase,
        credential_id: record.credential_id,
        receiver: record.receiver,
        terminal: record.terminal,
        cleanup_pending: record.cleanup_pending,
        activation_stopped: value.stopped.as_ref().map(stopped),
    })
}

#[cfg(test)]
#[path = "../../tests/device_linking/phone_endpoint.rs"]
mod tests;
