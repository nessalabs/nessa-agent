use nessa_account_key::domain::LINK_KEY_START;
use nessa_cloud_sealing::{bound, Field};
use ring::digest::{digest, SHA256};

const FOR_ROOM: &str = "nessa page key";
const FOR_LINK: &str = "nessa page link key";
const REVISION_DIGITS: usize = 8;

fn hex(fields: &[Field<'_>], bytes: usize) -> String {
    let named = digest(&SHA256, &bound(fields));
    named.as_ref()[..bytes]
        .iter()
        .fold(String::new(), |text, byte| format!("{text}{byte:02x}"))
}

#[must_use]
pub fn key_for_room(room: &str) -> String {
    let fields = [Field::Text(FOR_ROOM), Field::Text(room)];
    let name = format!("key_{}", hex(&fields, 16));
    match name.strip_prefix(LINK_KEY_START) {
        Some(rest) => format!("key_0fff{rest}"),
        None => name,
    }
}

#[must_use]
pub fn key_for_link(page: &str, revision: u64) -> String {
    let revision = format!("{revision:0REVISION_DIGITS$x}");
    let fields = [
        Field::Text(FOR_LINK),
        Field::Text(page),
        Field::Text(&revision),
    ];
    format!("{LINK_KEY_START}{revision}{}", hex(&fields, 10))
}

#[must_use]
pub fn is_link_key(page: &str, key: &str) -> bool {
    key.strip_prefix(LINK_KEY_START)
        .and_then(|name| name.get(..REVISION_DIGITS))
        .and_then(|revision| u64::from_str_radix(revision, 16).ok())
        .is_some_and(|revision| key_for_link(page, revision) == key)
}
