use std::fmt;

use nessa_protocol::nessa_cloud::encode_hex;

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct IssuerPublicKey([u8; 32]);

impl IssuerPublicKey {
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

impl fmt::Debug for IssuerPublicKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "IssuerPublicKey({})", encode_hex(&self.0))
    }
}
