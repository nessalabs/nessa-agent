use ring::digest::{digest, SHA256};

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

#[must_use]
pub fn digest_of(bytes: &[u8]) -> String {
    format!("sha256:{}", hex(digest(&SHA256, bytes).as_ref()))
}

#[must_use]
pub fn request_key(organization: &str, principal: &str, action: &str, request: &str) -> String {
    let named = format!("{organization}\0{principal}\0{action}\0{request}");
    hex(digest(&SHA256, named.as_bytes()).as_ref())
}

#[must_use]
pub fn request_id_for(action: &str, page: &str, request: &str) -> String {
    let named = format!("{action}\0{page}\0{request}");
    format!(
        "request_{}",
        hex(&digest(&SHA256, named.as_bytes()).as_ref()[..16])
    )
}
