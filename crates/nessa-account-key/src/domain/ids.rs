use nessa_cloud_sealing::DEVICE_PREFIX;
use ring::digest::{digest, SHA256};

fn with_hex(prefix: &str, bytes: &[u8]) -> String {
    bytes
        .iter()
        .fold(prefix.to_owned(), |text, byte| format!("{text}{byte:02x}"))
}

#[must_use]
pub fn has_hex(text: &str, prefix: &str, digits: usize) -> bool {
    text.strip_prefix(prefix).is_some_and(|rest| {
        rest.len() == digits
            && rest
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    })
}

#[must_use]
pub fn device_id(gateway_public_key: &[u8; 32]) -> String {
    with_hex(
        DEVICE_PREFIX,
        &digest(&SHA256, gateway_public_key).as_ref()[..16],
    )
}
