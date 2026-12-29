use std::net::SocketAddr;
use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth_pairing::{
    application::pairing::OwnerDecision,
    domain::pairing::{
        ConsentClass, DeviceKey, InvitationId, OwnerPhoneRequest, OwnerPhoneRequestId,
        OwnerPhoneSource, PairingRecord,
    },
};
use nessa_auth_ports::{application::session::AuthenticatedSession, domain::Resource};
use nessa_contract_machines::methods::{
    PairingsApprove, PairingsCancel, PairingsCreate, PairingsDeny, PairingsGet,
    PairingsGetAccountDevices, PairingsGetTunnel, PairingsList, PairingsSetAccountDevices,
    PairingsSetLinking, PairingsSetTunnel, PhonesAuthorize, PhonesGetAuthorization,
    PhonesGetEndpoint,
};
use nessa_device_pairing::application::{Approval, LinkingSwitch, NativeLinking};
use nessa_device_pairing::infrastructure::{
    PairingOwnerCommands, PairingRuntimeError, PhoneAuthorization,
};
use nessa_device_pairing::tunnel::application::TunnelView;
use nessa_gateway_frame::Routes;
use nessa_protocol::relay::RelayAddress;
use zeroize::Zeroizing;

mod invitations;
mod phone;
mod reach;
mod refusals;

use refusals::NotPaired;

pub struct Invited {
    pub code: Zeroizing<String>,
    pub record: PairingRecord,
}

#[async_trait]
pub trait OwnersPairing: Send + Sync {
    async fn create(
        &self,
        session: &AuthenticatedSession,
        class: ConsentClass,
        same_person: bool,
    ) -> Result<Invited, PairingRuntimeError>;

    async fn pending(
        &self,
        session: &AuthenticatedSession,
    ) -> Result<Box<[PairingRecord]>, PairingRuntimeError>;

    async fn status(
        &self,
        session: &AuthenticatedSession,
        invitation: InvitationId,
    ) -> Result<PairingRecord, PairingRuntimeError>;

    async fn approve(
        &self,
        session: &AuthenticatedSession,
        invitation: InvitationId,
        device: DeviceKey,
    ) -> Result<Approval, PairingRuntimeError>;

    async fn decide(
        &self,
        session: &AuthenticatedSession,
        invitation: InvitationId,
        decision: OwnerDecision,
    ) -> Result<PairingRecord, PairingRuntimeError>;

    async fn authorize_phone(
        &self,
        session: &AuthenticatedSession,
        request: OwnerPhoneRequest,
        signature: [u8; 64],
    ) -> Result<PhoneAuthorization, PairingRuntimeError>;

    async fn phone_status(
        &self,
        session: &AuthenticatedSession,
        source: OwnerPhoneSource,
        request: OwnerPhoneRequestId,
        digest: [u8; 32],
    ) -> Result<PhoneAuthorization, PairingRuntimeError>;

    fn native_endpoint(&self) -> Option<(SocketAddr, [u8; 44])>;

    fn tell_introductions_again(&self);
}

#[async_trait]
impl OwnersPairing for PairingOwnerCommands {
    async fn create(
        &self,
        session: &AuthenticatedSession,
        class: ConsentClass,
        same_person: bool,
    ) -> Result<Invited, PairingRuntimeError> {
        let created = PairingOwnerCommands::create(self, session, class, same_person).await?;
        let shown = created.code().display_bytes();
        Ok(Invited {
            code: Zeroizing::new(shown.iter().copied().map(char::from).collect()),
            record: created.record().clone(),
        })
    }

    async fn pending(
        &self,
        session: &AuthenticatedSession,
    ) -> Result<Box<[PairingRecord]>, PairingRuntimeError> {
        PairingOwnerCommands::pending(self, session).await
    }

    async fn status(
        &self,
        session: &AuthenticatedSession,
        invitation: InvitationId,
    ) -> Result<PairingRecord, PairingRuntimeError> {
        PairingOwnerCommands::status(self, session, invitation).await
    }

    async fn approve(
        &self,
        session: &AuthenticatedSession,
        invitation: InvitationId,
        device: DeviceKey,
    ) -> Result<Approval, PairingRuntimeError> {
        PairingOwnerCommands::approve(self, session, invitation, device).await
    }

    async fn decide(
        &self,
        session: &AuthenticatedSession,
        invitation: InvitationId,
        decision: OwnerDecision,
    ) -> Result<PairingRecord, PairingRuntimeError> {
        PairingOwnerCommands::decide(self, session, invitation, decision).await
    }

    async fn authorize_phone(
        &self,
        session: &AuthenticatedSession,
        request: OwnerPhoneRequest,
        signature: [u8; 64],
    ) -> Result<PhoneAuthorization, PairingRuntimeError> {
        PairingOwnerCommands::authorize_phone(self, session, request, signature).await
    }

    async fn phone_status(
        &self,
        session: &AuthenticatedSession,
        source: OwnerPhoneSource,
        request: OwnerPhoneRequestId,
        digest: [u8; 32],
    ) -> Result<PhoneAuthorization, PairingRuntimeError> {
        PairingOwnerCommands::phone_status(self, session, source, request, digest).await
    }

    fn native_endpoint(&self) -> Option<(SocketAddr, [u8; 44])> {
        PairingOwnerCommands::native_endpoint(self)
    }

    fn tell_introductions_again(&self) {
        PairingOwnerCommands::tell_introductions_again(self);
    }
}

pub struct DeviceLinkingArea {
    pub gateway: Resource,
    pub pairing: Option<Arc<dyn OwnersPairing>>,
    pub linking: Option<Arc<dyn NativeLinking>>,
    pub served: LinkingSwitch,
    pub tunnel: Option<TunnelView>,
    pub relay: Option<RelayAddress>,
}

impl DeviceLinkingArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<PairingsCreate, _>(&area)
            .on::<PairingsList, _>(&area)
            .on::<PairingsGet, _>(&area)
            .on::<PairingsApprove, _>(&area)
            .on::<PairingsDeny, _>(&area)
            .on::<PairingsCancel, _>(&area)
            .on::<PairingsSetLinking, _>(&area)
            .on::<PairingsSetTunnel, _>(&area)
            .on::<PairingsGetTunnel, _>(&area)
            .on::<PairingsGetAccountDevices, _>(&area)
            .on::<PairingsSetAccountDevices, _>(&area)
            .on::<PhonesGetEndpoint, _>(&area)
            .on::<PhonesAuthorize, _>(&area)
            .on::<PhonesGetAuthorization, _>(&area)
    }

    fn pairing(&self) -> Result<&dyn OwnersPairing, NotPaired> {
        self.pairing
            .as_deref()
            .filter(|_| self.served.is_on())
            .ok_or(NotPaired)
    }
}
