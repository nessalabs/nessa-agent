use sha2::{Digest, Sha256};

pub const LOGIN_CODE_SECONDS: u64 = 120;

pub const WINDOW_CREDENTIAL_SECONDS: u64 = 30 * 24 * 60 * 60;

pub fn browser_actions() -> Vec<&'static str> {
    nessa_types::permissions::work_and(&nessa_types::permissions::GATEWAY_READER)
}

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

    pub fn digest(&self) -> [u8; 32] {
        Sha256::digest(self.0.as_bytes()).into()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoginGrant {
    pub credential_id: String,
    pub minter_credential_id: String,
}
