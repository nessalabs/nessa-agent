use super::{CreatedInvitation, GatewayPairing, PairingRuntimeError};
use crate::application::{AccountDevices, AccountDevicesChoice, Approval};
use nessa_auth_pairing::{
    adapters::pairing::{BoxedPairingEntropy, PairingEntropySource},
    application::pairing::OwnerDecision,
    domain::pairing::{
        ConsentClass, DeviceKey, InvitationId, OwnerPhoneRequest, OwnerPhoneRequestId,
        OwnerPhoneSource, PairingRecord,
    },
};
use nessa_auth_ports::application::session::AuthenticatedSession;
use std::{net::SocketAddr, sync::Arc};

pub struct PairingOwnerCommands {
    gateway: Arc<GatewayPairing>,
    entropy: PairingEntropySource,
}
impl PairingOwnerCommands {
    pub async fn authorize_phone(
        &self,
        session: &AuthenticatedSession,
        request: OwnerPhoneRequest,
        signature: [u8; 64],
    ) -> Result<super::PhoneAuthorization, PairingRuntimeError> {
        self.gateway
            .authorize_phone(
                session,
                request,
                signature,
                BoxedPairingEntropy((self.entropy)()),
            )
            .await
    }
    pub async fn phone_status(
        &self,
        session: &AuthenticatedSession,
        source: OwnerPhoneSource,
        request: OwnerPhoneRequestId,
        digest: [u8; 32],
    ) -> Result<super::PhoneAuthorization, PairingRuntimeError> {
        self.gateway
            .phone_status(session, source, request, digest)
            .await
    }
    pub fn native_endpoint(&self) -> Option<(SocketAddr, [u8; 44])> {
        self.gateway.native_endpoint()
    }
    pub fn introductions_changed(&self) -> tokio::sync::watch::Receiver<u64> {
        self.gateway.introductions_changed()
    }
    pub fn new(gateway: Arc<GatewayPairing>, entropy: PairingEntropySource) -> Self {
        Self { gateway, entropy }
    }
    #[cfg(any(test, feature = "test-support"))]
    pub fn with_entropy(mut self, entropy: PairingEntropySource) -> Self {
        self.entropy = entropy;
        self
    }
    pub async fn create(
        &self,
        session: &AuthenticatedSession,
        class: ConsentClass,
        same_person: bool,
    ) -> Result<CreatedInvitation, PairingRuntimeError> {
        self.gateway
            .create(
                session.clone(),
                class,
                same_person,
                BoxedPairingEntropy((self.entropy)()),
            )
            .await
    }
    pub async fn pending(
        &self,
        session: &AuthenticatedSession,
    ) -> Result<Box<[PairingRecord]>, PairingRuntimeError> {
        self.gateway.pending(session).await
    }
    pub async fn status(
        &self,
        session: &AuthenticatedSession,
        id: InvitationId,
    ) -> Result<PairingRecord, PairingRuntimeError> {
        self.gateway.owner_status(session, id).await
    }
    pub async fn approve(
        &self,
        session: &AuthenticatedSession,
        id: InvitationId,
        key: DeviceKey,
    ) -> Result<Approval, PairingRuntimeError> {
        self.gateway
            .approve(session, id, key, BoxedPairingEntropy((self.entropy)()))
            .await
    }
    pub async fn allow_introduced(
        &self,
        session: &AuthenticatedSession,
        id: InvitationId,
        key: DeviceKey,
        choice: &AccountDevicesChoice,
    ) -> Result<Approval, PairingRuntimeError> {
        self.gateway.record_allowed(session, id, key).await?;
        let choice = choice.clone();
        self.gateway
            .approve_while(
                session,
                id,
                key,
                BoxedPairingEntropy((self.entropy)()),
                move || choice.get() == AccountDevices::Always,
            )
            .await
    }
    pub fn tell_introductions_again(&self) {
        self.gateway.tell_introductions_again();
    }
    pub async fn decide(
        &self,
        session: &AuthenticatedSession,
        id: InvitationId,
        decision: OwnerDecision,
    ) -> Result<PairingRecord, PairingRuntimeError> {
        self.gateway.decide(session, id, decision).await
    }
}
