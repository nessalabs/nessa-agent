use nessa_cloud_contract::DeviceKind;

use crate::{bound, text::digest_text, Field};

#[derive(Clone, Copy, Debug)]
pub struct RequestStatement<'a> {
    pub audience: &'a str,
    pub token: &'a str,
    pub method: &'a str,
    pub target: &'a str,
    pub sent_at_ms: u64,
    pub body_hash: &'a [u8; 32],
}

pub fn request_statement(request: RequestStatement<'_>) -> Vec<u8> {
    bound(&[
        Field::Text("nessa-request/v1"),
        Field::Text(request.audience),
        Field::Text(request.token),
        Field::Text(request.method),
        Field::Text(request.target),
        Field::Number(request.sent_at_ms),
        Field::Bytes(request.body_hash),
    ])
}

#[derive(Clone, Copy, Debug)]
pub struct SigningInDevice<'a> {
    pub device: &'a str,
    pub kind: DeviceKind,
    pub name: &'a str,
    pub signing: &'a [u8; 32],
    pub sealing: &'a [u8; 32],
}

pub fn device_kind_text(kind: DeviceKind) -> &'static str {
    match kind {
        DeviceKind::Computer => "computer",
        DeviceKind::Phone => "phone",
        DeviceKind::Browser => "browser",
    }
}

impl SigningInDevice<'_> {
    fn fields(&self) -> [Field<'_>; 5] {
        [
            Field::Text(self.device),
            Field::Text(device_kind_text(self.kind)),
            Field::Text(self.name),
            Field::Bytes(self.signing),
            Field::Bytes(self.sealing),
        ]
    }
}

pub fn sign_in_promise(device: SigningInDevice<'_>) -> String {
    let mut fields = vec![Field::Text("nessa-sign-in-promise/v1")];
    fields.extend(device.fields());
    digest_text(&bound(&fields))
}

pub fn sign_in_statement(audience: &str, code: &str, device: SigningInDevice<'_>) -> Vec<u8> {
    let mut fields = vec![
        Field::Text("nessa-sign-in/v1"),
        Field::Text(audience),
        Field::Text(code),
    ];
    fields.extend(device.fields());
    bound(&fields)
}

#[derive(Clone, Copy, Debug)]
pub struct ReachStatement<'a> {
    pub account: &'a str,
    pub device: &'a str,
    pub relay: &'a str,
    pub native_key: &'a [u8; 32],
    pub sequence: u64,
}

pub fn reach_statement(reach: ReachStatement<'_>) -> Vec<u8> {
    bound(&[
        Field::Text("nessa-device-reach/v1"),
        Field::Text(reach.account),
        Field::Text(reach.device),
        Field::Text(reach.relay),
        Field::Bytes(reach.native_key),
        Field::Number(reach.sequence),
    ])
}

#[derive(Clone, Copy, Debug)]
pub struct IntroductionStatement<'a> {
    pub account: &'a str,
    pub device: &'a str,
    pub sign_in: &'a str,
    pub native_key: &'a [u8; 32],
    pub pairing_key: &'a [u8; 32],
    pub attempt: &'a [u8; 16],
    pub issued_at_ms: u64,
    pub name: &'a str,
    pub platform: &'a str,
}

pub fn introduction_statement(introduction: IntroductionStatement<'_>) -> Vec<u8> {
    bound(&[
        Field::Text("nessa-device-introduction/v1"),
        Field::Text(introduction.account),
        Field::Text(introduction.device),
        Field::Text(introduction.sign_in),
        Field::Bytes(introduction.native_key),
        Field::Bytes(introduction.pairing_key),
        Field::Bytes(introduction.attempt),
        Field::Number(introduction.issued_at_ms),
        Field::Text(introduction.name),
        Field::Text(introduction.platform),
    ])
}
