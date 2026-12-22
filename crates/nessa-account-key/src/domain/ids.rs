use nessa_cloud_sealing::{Entropy, SealingProblem};
use ring::digest::{digest, SHA256};

pub const DEVICE_PREFIX: &str = "device_";

fn with_hex(prefix: &str, bytes: &[u8]) -> String {
    bytes
        .iter()
        .fold(prefix.to_owned(), |text, byte| format!("{text}{byte:02x}"))
}

pub fn new_id(entropy: &dyn Entropy, prefix: &str) -> Result<String, SealingProblem> {
    let mut bytes = [0u8; 16];
    entropy.fill(&mut bytes)?;
    Ok(with_hex(prefix, &bytes))
}

#[must_use]
pub fn device_id(gateway_public_key: &[u8; 32]) -> String {
    with_hex(
        DEVICE_PREFIX,
        &digest(&SHA256, gateway_public_key).as_ref()[..16],
    )
}
