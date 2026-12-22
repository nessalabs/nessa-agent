use ring::digest::{digest, SHA256};

use crate::{bound, ApprovalNonce, Field, Halves};

#[derive(Clone, Copy, Debug)]
pub struct Asking<'a> {
    pub account: &'a str,
    pub device: &'a str,
    pub sealing: &'a [u8; 32],
    pub signing: &'a [u8; 32],
    pub nonce: &'a ApprovalNonce,
}

#[derive(Clone, Copy, Debug)]
pub struct Answering<'a> {
    pub by: &'a str,
    pub signing: &'a [u8; 32],
    pub nonce: &'a ApprovalNonce,
    pub version: u32,
    pub halves: &'a Halves,
}

pub fn approval_promise(asking: Asking<'_>) -> String {
    let hash = digest(
        &SHA256,
        &bound(&[
            Field::Text("nessa-approval/v1"),
            Field::Text(asking.account),
            Field::Text(asking.device),
            Field::Bytes(asking.sealing),
            Field::Bytes(asking.signing),
            Field::Bytes(asking.nonce.expose()),
        ]),
    );
    hash.as_ref()
        .iter()
        .fold(String::from("sha256:"), |mut text, byte| {
            text.push_str(&format!("{byte:02x}"));
            text
        })
}

pub fn approval_number(asking: Asking<'_>, answering: Answering<'_>) -> String {
    let hash = digest(
        &SHA256,
        &bound(&[
            Field::Text("nessa-approval-number/v1"),
            Field::Text(asking.account),
            Field::Text(asking.device),
            Field::Bytes(asking.sealing),
            Field::Bytes(asking.signing),
            Field::Bytes(asking.nonce.expose()),
            Field::Text(answering.by),
            Field::Bytes(answering.signing),
            Field::Bytes(answering.nonce.expose()),
            Field::Number(answering.version.into()),
            Field::Bytes(&answering.halves.sealing),
            Field::Bytes(&answering.halves.signing),
        ]),
    );
    let mut first = [0u8; 8];
    first.copy_from_slice(&hash.as_ref()[..8]);
    format!("{:06}", u64::from_be_bytes(first) % 1_000_000)
}
