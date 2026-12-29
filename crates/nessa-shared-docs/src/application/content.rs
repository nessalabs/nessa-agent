use nessa_cloud_contract::{ChangePart, LiveContent};
use nessa_cloud_sealing::{from_text, to_text};
use ring::digest::{digest, SHA256};
use std::ops::Deref;

pub(crate) const fn part_name(part: ChangePart) -> &'static str {
    match part {
        ChangePart::Content => "content",
        ChangePart::Action => "action",
        ChangePart::Comment => "comment",
    }
}

#[must_use]
pub fn written(bytes: &[u8]) -> LiveContent {
    LiveContent {
        data: to_text(bytes),
    }
}

#[must_use]
pub fn read(content: &LiveContent) -> Option<Vec<u8>> {
    Some(from_text(&content.data).ok()?.deref().to_vec())
}

#[must_use]
pub fn digest_of(bytes: &[u8]) -> String {
    digest(&SHA256, bytes)
        .as_ref()
        .iter()
        .fold(String::from("sha256:"), |text, byte| {
            format!("{text}{byte:02x}")
        })
}
