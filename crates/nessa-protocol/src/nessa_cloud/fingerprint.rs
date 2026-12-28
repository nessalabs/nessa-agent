use super::hex::encode_hex;
use nessa_auth_pairing::{adapters::pairing::spki_of, domain::pairing::DeviceKey};
use sha2::{Digest, Sha256};

const SHORT_HEX_DIGITS: usize = 16;
const GROUP_DIGITS: usize = 4;

pub fn spki_fingerprint(key: &[u8; 32]) -> String {
    encode_hex(&Sha256::digest(spki_of(&DeviceKey::new(*key))))
}

pub fn short_fingerprint(full: &str) -> Option<String> {
    let prefix = full.get(..SHORT_HEX_DIGITS)?;
    if !prefix.bytes().all(|digit| digit.is_ascii_hexdigit()) {
        return None;
    }
    let upper = prefix.to_ascii_uppercase();
    let groups: Vec<&str> = (0..SHORT_HEX_DIGITS)
        .step_by(GROUP_DIGITS)
        .map(|start| &upper[start..start + GROUP_DIGITS])
        .collect();
    Some(groups.join(" "))
}

pub fn short_fingerprint_of(key: &[u8; 32]) -> String {
    short_fingerprint(&spki_fingerprint(key)).expect("a SHA-256 hex digest has 64 hex digits")
}
