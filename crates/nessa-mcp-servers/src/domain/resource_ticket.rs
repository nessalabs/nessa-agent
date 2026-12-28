use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use sha2::{Digest, Sha256};
use std::fmt;

pub fn resource_ticket(bytes: [u8; 32]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct ResourceTicketDigest([u8; 32]);
impl ResourceTicketDigest {
    pub fn of(ticket: impl AsRef<[u8]>) -> Self {
        Self(Sha256::digest(ticket.as_ref()).into())
    }

    pub fn to_hex(&self) -> String {
        self.0.iter().map(|byte| format!("{byte:02x}")).collect()
    }
}
impl fmt::Debug for ResourceTicketDigest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ResourceTicketDigest({})", self.to_hex())
    }
}

#[cfg(test)]
#[path = "../../tests/mcp_servers/resource_ticket.rs"]
mod tests;
