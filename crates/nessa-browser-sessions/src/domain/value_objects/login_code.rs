use sha2::{Digest, Sha256};

/// How long a login code waits to be claimed, in seconds.
pub const LOGIN_CODE_SECONDS: u64 = 120;

pub const WINDOW_CREDENTIAL_SECONDS: u64 = 30 * 24 * 60 * 60;

/// The grants `nessa auth token` issues a pasted-token browser.
pub fn browser_actions() -> Vec<&'static str> {
    nessa_types::permissions::work_and(&nessa_types::permissions::GATEWAY_READER)
}

/// A login code's text: 64 lowercase hexadecimal characters, the encoding of
/// 32 random bytes.
#[derive(Clone, PartialEq, Eq)]
pub struct LoginCode(Box<str>);

impl LoginCode {
    pub fn new(value: &str) -> Option<Self> {
        (value.len() == 64
            && value
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)))
        .then(|| Self(value.into()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The SHA-256 digest the gateway keeps in place of the code.
    pub fn digest(&self) -> [u8; 32] {
        Sha256::digest(self.0.as_bytes()).into()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoginGrant {
    pub credential_id: String,
    pub minter_credential_id: String,
}
