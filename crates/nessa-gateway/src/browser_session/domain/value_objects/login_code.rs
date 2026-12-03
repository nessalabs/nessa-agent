use sha2::{Digest, Sha256};

/// How long a login code waits to be claimed, in seconds.
pub const LOGIN_CODE_SECONDS: u64 = 120;

/// The grants a browser credential carries: what `nessa auth token` issues and
/// what a claimed login code mints, and nothing else.
pub const BROWSER_ACTIONS: [&str; 2] = ["server.read", "conversation.write"];

/// The one principal every browser the same owner signs in with a login code
/// acts as, so the chats one browser made are there in the next.
pub fn browser_principal(issuer_principal_id: &str) -> String {
    format!("browser:{issuer_principal_id}")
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

/// Who a claimed code's credential is issued by and as: chosen when the code
/// is minted, by the owner who asked for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoginGrant {
    pub credential_id: String,
    pub principal_id: String,
    pub issuer_principal_id: String,
    pub organization_id: String,
    pub credential_expires_at: Option<u64>,
}
