use nessa_cloud_contract::{Device, DeviceKind, DeviceReach};
use nessa_cloud_sealing::{
    from_text, from_text_32, reach_statement, sign_in_promise, sign_in_statement, signed_by,
    ReachStatement, SigningInDevice,
};

use super::ServiceAddress;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceCard {
    pub device: String,
    pub kind: DeviceKind,
    pub name: String,
    pub signing: [u8; 32],
    pub sealing: [u8; 32],
}

impl DeviceCard {
    fn signing_in(&self) -> SigningInDevice<'_> {
        SigningInDevice {
            device: &self.device,
            kind: self.kind,
            name: &self.name,
            signing: &self.signing,
            sealing: &self.sealing,
        }
    }

    pub fn promise(&self) -> String {
        sign_in_promise(self.signing_in())
    }

    pub fn statement(&self, audience: &ServiceAddress, code: &str) -> Vec<u8> {
        sign_in_statement(audience.as_str(), code, self.signing_in())
    }

    pub(crate) fn kind_text(&self) -> &'static str {
        match self.kind {
            DeviceKind::Computer => "computer",
            DeviceKind::Phone => "phone",
            DeviceKind::Browser => "browser",
        }
    }

    pub(crate) fn is_shown_by(&self, device: &Device) -> bool {
        device.device == self.device
            && device.kind == self.kind
            && from_text_32(&device.signing) == Ok(self.signing)
            && from_text_32(&device.sealing) == Ok(self.sealing)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ReachClaim<'a> {
    pub relay: &'a str,
    pub native_key: &'a [u8; 32],
    pub sequence: u64,
}

impl ReachClaim<'_> {
    pub(crate) fn statement(&self, account: &str, device: &str) -> Vec<u8> {
        reach_statement(ReachStatement {
            account,
            device,
            relay: self.relay,
            native_key: self.native_key,
            sequence: self.sequence,
        })
    }
}

pub fn is_reach_of(account: &str, device: &str, signing: &[u8; 32], reach: &DeviceReach) -> bool {
    let (Ok(native_key), Ok(signature)) =
        (from_text_32(&reach.native_key), from_text(&reach.signature))
    else {
        return false;
    };
    let claim = ReachClaim {
        relay: &reach.relay,
        native_key: &native_key,
        sequence: reach.sequence,
    };
    signed_by(signing, &claim.statement(account, device), &signature)
}
