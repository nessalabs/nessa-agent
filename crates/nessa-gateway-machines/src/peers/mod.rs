use std::net::SocketAddr;
use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth_pairing::{adapters::pairing::ManualCode, domain::pairing::DeviceKey};
use nessa_auth_ports::domain::PrincipalId;
use nessa_client_core::retained::FollowRule;
use nessa_contract_machines::methods::{
    PeerGatewaysAdd, PeerGatewaysAddError, PeerGatewaysList, PeerGatewaysListError,
    PeerGatewaysRemove, PeerGatewaysRemoveError, PeerGatewaysSetCopied, PeerGatewaysSetCopiedError,
    PeerGatewaysSetRelay, PeerGatewaysSetRelayError,
};
use nessa_contract_machines::shapes::{
    PeerGateway, PeerGatewaysAddParams, PeerGatewaysListResult, PeerGatewaysRemoveParams,
    PeerGatewaysSetCopiedParams, PeerGatewaysSetCopiedResult, PeerGatewaysSetRelayParams,
};
use nessa_device_pairing::application::LinkingSwitch;
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
use nessa_peer_gateways::infrastructure::{
    FollowChoice, PeerCommands, PeerEntry, PeerError, PeerSync,
};
use nessa_product_values::{NoParams, SharedRefusal};
use nessa_protocol::relay::RelayAddress;

mod refusals;
mod told;

use refusals::{ByPeer, NotPaired};

#[async_trait]
pub trait OwnersPeers: Send + Sync {
    async fn enroll(
        &self,
        address: SocketAddr,
        relay: Option<RelayAddress>,
        code: ManualCode,
        by: &PrincipalId,
    ) -> Result<PeerEntry, PeerError>;

    async fn list(&self) -> Result<Vec<(PeerEntry, Option<PeerSync>)>, PeerError>;

    async fn relay(
        &self,
        peer: DeviceKey,
        relay: Option<RelayAddress>,
        by: &PrincipalId,
    ) -> Result<PeerEntry, PeerError>;

    async fn forget(&self, peer: DeviceKey, by: &PrincipalId) -> Result<PeerEntry, PeerError>;

    async fn follow(
        &self,
        peer: DeviceKey,
        rule: FollowRule,
        by: &PrincipalId,
    ) -> Result<FollowChoice, PeerError>;
}

#[async_trait]
impl OwnersPeers for PeerCommands {
    async fn enroll(
        &self,
        address: SocketAddr,
        relay: Option<RelayAddress>,
        code: ManualCode,
        by: &PrincipalId,
    ) -> Result<PeerEntry, PeerError> {
        PeerCommands::enroll(self, address, relay, code, by).await
    }

    async fn list(&self) -> Result<Vec<(PeerEntry, Option<PeerSync>)>, PeerError> {
        PeerCommands::list(self).await
    }

    async fn relay(
        &self,
        peer: DeviceKey,
        relay: Option<RelayAddress>,
        by: &PrincipalId,
    ) -> Result<PeerEntry, PeerError> {
        PeerCommands::relay(self, peer, relay, by).await
    }

    async fn forget(&self, peer: DeviceKey, by: &PrincipalId) -> Result<PeerEntry, PeerError> {
        PeerCommands::forget(self, peer, by).await
    }

    async fn follow(
        &self,
        peer: DeviceKey,
        rule: FollowRule,
        by: &PrincipalId,
    ) -> Result<FollowChoice, PeerError> {
        PeerCommands::follow(self, peer, rule, by).await
    }
}

pub struct PeersArea {
    pub peers: Option<Arc<dyn OwnersPeers>>,
    pub served: LinkingSwitch,
}

impl PeersArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<PeerGatewaysAdd, _>(&area)
            .on::<PeerGatewaysList, _>(&area)
            .on::<PeerGatewaysSetRelay, _>(&area)
            .on::<PeerGatewaysRemove, _>(&area)
            .on::<PeerGatewaysSetCopied, _>(&area)
    }

    fn peers(&self) -> Result<&dyn OwnersPeers, NotPaired> {
        self.peers
            .as_deref()
            .filter(|_| self.served.is_on())
            .ok_or(NotPaired)
    }
}

fn unreadable<E, T>(_: T) -> Refused<E> {
    Refused::Shared(SharedRefusal::InvalidRequest)
}

fn relay_named<E>(relay: Option<String>) -> Result<Option<RelayAddress>, Refused<E>> {
    relay
        .map(RelayAddress::try_from)
        .transpose()
        .map_err(unreadable)
}

#[async_trait]
impl Handle<PeerGatewaysAdd> for PeersArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PeerGatewaysAddParams,
    ) -> Result<PeerGateway, Refused<PeerGatewaysAddError>> {
        let peers = self.peers()?;
        let address = params.address.parse::<SocketAddr>().map_err(unreadable)?;
        let code = ManualCode::parse(params.code.as_bytes()).map_err(unreadable)?;
        let relay = relay_named(params.relay)?;
        let by = caller.principal();
        let enrolled = peers
            .enroll(address, relay, code, by)
            .await
            .map_err(ByPeer)?;
        Ok(told::peer(&enrolled, None))
    }
}

#[async_trait]
impl Handle<PeerGatewaysList> for PeersArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<PeerGatewaysListResult, Refused<PeerGatewaysListError>> {
        let entries = self.peers()?.list().await.map_err(ByPeer)?;
        let items = entries
            .iter()
            .map(|(entry, sync)| told::peer(entry, sync.as_ref()));
        Ok(PeerGatewaysListResult {
            items: items.collect(),
        })
    }
}

#[async_trait]
impl Handle<PeerGatewaysSetRelay> for PeersArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PeerGatewaysSetRelayParams,
    ) -> Result<PeerGateway, Refused<PeerGatewaysSetRelayError>> {
        let peers = self.peers()?;
        let relay = relay_named(params.relay)?;
        let peer = DeviceKey::new(params.peer_key);
        let kept = peers
            .relay(peer, relay, caller.principal())
            .await
            .map_err(ByPeer)?;
        Ok(told::peer(&kept, None))
    }
}

#[async_trait]
impl Handle<PeerGatewaysRemove> for PeersArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PeerGatewaysRemoveParams,
    ) -> Result<PeerGateway, Refused<PeerGatewaysRemoveError>> {
        let peer = DeviceKey::new(params.peer_key);
        let forgotten = self
            .peers()?
            .forget(peer, caller.principal())
            .await
            .map_err(ByPeer)?;
        Ok(told::peer(&forgotten, None))
    }
}

#[async_trait]
impl Handle<PeerGatewaysSetCopied> for PeersArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PeerGatewaysSetCopiedParams,
    ) -> Result<PeerGatewaysSetCopiedResult, Refused<PeerGatewaysSetCopiedError>> {
        let peers = self.peers()?;
        let rule = FollowRule::new(params.sessions, params.keep_bytes).map_err(unreadable)?;
        let peer = DeviceKey::new(params.peer_key);
        let choice = peers
            .follow(peer, rule, caller.principal())
            .await
            .map_err(ByPeer)?;
        Ok(PeerGatewaysSetCopiedResult {
            peer_key: params.peer_key,
            sessions: choice.rule.conversations().to_vec(),
            keep_bytes: choice.rule.keep_bytes(),
            replica_reset: choice.replica_reset,
        })
    }
}
