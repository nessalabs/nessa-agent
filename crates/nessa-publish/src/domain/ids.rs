use sha2::{Digest as _, Sha256};

pub fn digest(bytes: &[u8]) -> String {
    format!("sha256:{}", hex::encode(Sha256::digest(bytes)))
}

pub fn request_id(asked: &str, step: &str) -> String {
    let mut hash = Sha256::new();
    for part in ["nessa-page-request-v1", asked, step] {
        hash.update((part.len() as u64).to_be_bytes());
        hash.update(part.as_bytes());
    }
    format!("request_{}", hex::encode(&hash.finalize()[..16]))
}
