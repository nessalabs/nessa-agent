use async_trait::async_trait;
use nessa_contract_machines::methods::{
    PairingsGetAccountDevices, PairingsGetAccountDevicesError, PairingsGetTunnel,
    PairingsGetTunnelError, PairingsSetAccountDevices, PairingsSetAccountDevicesError,
    PairingsSetLinking, PairingsSetLinkingError, PairingsSetTunnel, PairingsSetTunnelError,
};
use nessa_contract_machines::shapes::{
    PairingAccountDevices, PairingLinkingApply, PairingTunnelMode, PairingTunnelStatus,
    PairingsGetAccountDevicesResult, PairingsGetTunnelResult, PairingsSetAccountDevicesParams,
    PairingsSetAccountDevicesResult, PairingsSetLinkingParams, PairingsSetLinkingResult,
    PairingsSetTunnelParams, PairingsSetTunnelResult,
};
use nessa_device_pairing::application::{
    AccountDevices, LinkingApply, LinkingCaller, TunnelRequest,
};
use nessa_device_pairing::tunnel::application::{TunnelMode, TunnelStatus, TunnelToken};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::{NoParams, SharedRefusal, MAX_REQUEST_ID_BYTES};
use nessa_protocol::tunnel::TunnelAddress;

use super::refusals::ByLinking;
use super::DeviceLinkingArea;

fn named(caller: &Caller) -> LinkingCaller {
    LinkingCaller {
        organization_id: caller.organization().as_str().to_owned(),
        principal_id: caller.principal().as_str().to_owned(),
        credential_id: caller.credential().as_str().to_owned(),
    }
}

fn applies(how: LinkingApply) -> PairingLinkingApply {
    match how {
        LinkingApply::Unchanged => PairingLinkingApply::Unchanged,
        LinkingApply::Started => PairingLinkingApply::Started,
        LinkingApply::Restarting => PairingLinkingApply::Restarting,
    }
}

fn told_mode(mode: TunnelMode) -> PairingTunnelMode {
    match mode {
        TunnelMode::Quick => PairingTunnelMode::Quick,
        TunnelMode::Named => PairingTunnelMode::Named,
    }
}

fn mode_of(mode: PairingTunnelMode) -> TunnelMode {
    match mode {
        PairingTunnelMode::Quick => TunnelMode::Quick,
        PairingTunnelMode::Named => TunnelMode::Named,
    }
}

fn asked(params: PairingsSetTunnelParams) -> Option<TunnelRequest> {
    let hostname = params.hostname.map(TunnelAddress::try_from);
    let token = match params.token {
        Some(token) => Some(TunnelToken::new(token)?),
        None => None,
    };
    Some(TunnelRequest {
        enabled: params.enabled,
        mode: params.mode.map(mode_of),
        hostname: hostname.transpose().ok()?,
        token,
    })
}

#[async_trait]
impl Handle<PairingsSetLinking> for DeviceLinkingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PairingsSetLinkingParams,
    ) -> Result<PairingsSetLinkingResult, Refused<PairingsSetLinkingError>> {
        let linking = self
            .linking
            .as_ref()
            .ok_or(Refused::Shared(SharedRefusal::Unavailable))?;
        let change = linking
            .set(named(caller), params.enabled)
            .await
            .map_err(ByLinking)?;
        Ok(PairingsSetLinkingResult {
            enabled: change.enabled,
            applies: applies(change.applies),
        })
    }
}

#[async_trait]
impl Handle<PairingsSetTunnel> for DeviceLinkingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PairingsSetTunnelParams,
    ) -> Result<PairingsSetTunnelResult, Refused<PairingsSetTunnelError>> {
        let request = asked(params).ok_or(Refused::Shared(SharedRefusal::InvalidRequest))?;
        let linking = self
            .linking
            .as_ref()
            .ok_or(Refused::Shared(SharedRefusal::Unavailable))?;
        let change = linking
            .set_tunnel(named(caller), request)
            .await
            .map_err(ByLinking)?;
        Ok(PairingsSetTunnelResult {
            enabled: change.enabled,
            mode: told_mode(change.mode),
            applies: applies(change.applies),
        })
    }
}

#[async_trait]
impl Handle<PairingsGetTunnel> for DeviceLinkingArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<PairingsGetTunnelResult, Refused<PairingsGetTunnelError>> {
        let linking = self
            .linking
            .as_ref()
            .ok_or(Refused::Shared(SharedRefusal::Unavailable))?;
        let saved = linking.tunnel().await.map_err(ByLinking)?;
        let live = self
            .tunnel
            .as_ref()
            .map(|tunnel| tunnel.status.borrow().clone());
        let (status, address, failure) = match live {
            None => (PairingTunnelStatus::Off, None, None),
            Some(TunnelStatus::Starting) => (PairingTunnelStatus::Starting, None, None),
            Some(TunnelStatus::Ready(address)) => {
                let address = address.as_str().to_owned();
                (PairingTunnelStatus::Ready, Some(address), None)
            }
            Some(TunnelStatus::Failed(failure)) => {
                let failure = failure.as_str().to_owned();
                (PairingTunnelStatus::Failed, None, Some(failure))
            }
        };
        Ok(PairingsGetTunnelResult {
            enabled: saved.enabled,
            mode: told_mode(saved.mode),
            hostname: saved.hostname.map(String::from),
            has_token: saved.has_token,
            ingress: saved.ingress.to_string(),
            status,
            address,
            failure,
            relay: self
                .relay
                .as_ref()
                .filter(|_| self.served.is_on())
                .map(|relay| relay.as_str().to_owned()),
        })
    }
}

fn told_devices(devices: AccountDevices) -> PairingAccountDevices {
    match devices {
        AccountDevices::Ask => PairingAccountDevices::Ask,
        AccountDevices::Always => PairingAccountDevices::Always,
    }
}

#[async_trait]
impl Handle<PairingsGetAccountDevices> for DeviceLinkingArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<PairingsGetAccountDevicesResult, Refused<PairingsGetAccountDevicesError>> {
        let linking = self
            .linking
            .as_ref()
            .ok_or(Refused::Shared(SharedRefusal::Unavailable))?;
        Ok(PairingsGetAccountDevicesResult {
            allow: told_devices(linking.account_devices()),
        })
    }
}

#[async_trait]
impl Handle<PairingsSetAccountDevices> for DeviceLinkingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PairingsSetAccountDevicesParams,
    ) -> Result<PairingsSetAccountDevicesResult, Refused<PairingsSetAccountDevicesError>> {
        let linking = self
            .linking
            .as_ref()
            .ok_or(Refused::Shared(SharedRefusal::Unavailable))?;
        if !(1..=MAX_REQUEST_ID_BYTES).contains(&params.request_id.len()) {
            return Err(Refused::Shared(SharedRefusal::InvalidRequest));
        }
        let devices = match params.allow {
            PairingAccountDevices::Ask => AccountDevices::Ask,
            PairingAccountDevices::Always => AccountDevices::Always,
        };
        let saved = linking
            .set_account_devices(named(caller), params.request_id, devices)
            .await
            .map_err(ByLinking)?;
        if let Some(pairing) = &self.pairing {
            pairing.tell_introductions_again();
        }
        Ok(PairingsSetAccountDevicesResult {
            allow: told_devices(saved),
        })
    }
}
