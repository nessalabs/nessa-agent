use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use ring::digest::{digest, SHA256};

use crate::SealingProblem;

pub fn to_text(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

pub fn from_text(text: &str) -> Result<Vec<u8>, SealingProblem> {
    URL_SAFE_NO_PAD
        .decode(text)
        .map_err(|_| SealingProblem::Malformed)
}

pub fn from_text_32(text: &str) -> Result<[u8; 32], SealingProblem> {
    from_text(text)?
        .try_into()
        .map_err(|_| SealingProblem::Malformed)
}

pub(crate) fn hash_text(hash: &[u8]) -> String {
    hash.iter().fold(String::from("sha256:"), |mut text, byte| {
        text.push_str(&format!("{byte:02x}"));
        text
    })
}

pub(crate) fn digest_text(bytes: &[u8]) -> String {
    hash_text(digest(&SHA256, bytes).as_ref())
}
