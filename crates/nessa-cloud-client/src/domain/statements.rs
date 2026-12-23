use nessa_cloud_contract::{Device, DeviceKind, DeviceReach};
use nessa_cloud_sealing::{bound, from_text, from_text_32, signed_by, Field};
use sha2::{Digest, Sha256};

use super::{Method, ServiceAddress};

#[derive(Clone, Copy, Debug)]
pub struct SignedRequest<'a> {
    pub audience: &'a ServiceAddress,
    pub token: &'a str,
    pub method: Method,
    pub target: &'a str,
    pub sent_at_ms: u64,
    pub body_hash: &'a [u8; 32],
}

pub fn request_statement(request: SignedRequest<'_>) -> Vec<u8> {
    bound(&[
        Field::Text("nessa-request/v1"),
        Field::Text(request.audience.as_str()),
        Field::Text(request.token),
        Field::Text(request.method.as_str()),
        Field::Text(request.target),
        Field::Number(request.sent_at_ms),
        Field::Bytes(request.body_hash),
    ])
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceCard {
    pub device: String,
    pub kind: DeviceKind,
    pub name: String,
    pub signing: [u8; 32],
    pub sealing: [u8; 32],
}

impl DeviceCard {
    pub(crate) fn kind_text(&self) -> &'static str {
        match self.kind {
            DeviceKind::Computer => "computer",
            DeviceKind::Phone => "phone",
            DeviceKind::Browser => "browser",
        }
    }

    fn fields(&self) -> [Field<'_>; 5] {
        [
            Field::Text(&self.device),
            Field::Text(self.kind_text()),
            Field::Text(&self.name),
            Field::Bytes(&self.signing),
            Field::Bytes(&self.sealing),
        ]
    }

    pub(crate) fn is_shown_by(&self, device: &Device) -> bool {
        device.device == self.device
            && device.kind == self.kind
            && from_text_32(&device.signing) == Ok(self.signing)
            && from_text_32(&device.sealing) == Ok(self.sealing)
    }
}

pub fn sign_in_promise(card: &DeviceCard) -> String {
    let mut fields = vec![Field::Text("nessa-sign-in-promise/v1")];
    fields.extend(card.fields());
    format!("sha256:{}", hex::encode(Sha256::digest(bound(&fields))))
}

pub fn sign_in_statement(audience: &ServiceAddress, code: &str, card: &DeviceCard) -> Vec<u8> {
    let mut fields = vec![
        Field::Text("nessa-sign-in/v1"),
        Field::Text(audience.as_str()),
        Field::Text(code),
    ];
    fields.extend(card.fields());
    bound(&fields)
}

#[derive(Clone, Copy, Debug)]
pub struct ReachClaim<'a> {
    pub relay: &'a str,
    pub native_key: &'a [u8; 32],
    pub sequence: u64,
}

impl ReachClaim<'_> {
    pub(crate) fn statement(&self, account: &str, device: &str) -> Vec<u8> {
        bound(&[
            Field::Text("nessa-device-reach/v1"),
            Field::Text(account),
            Field::Text(device),
            Field::Text(self.relay),
            Field::Bytes(self.native_key),
            Field::Number(self.sequence),
        ])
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
