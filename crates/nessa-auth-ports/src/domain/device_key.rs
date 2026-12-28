use super::lower_hex;

pub const DEVICE_KEY_BYTES: usize = 32;
pub const PEER_PRINCIPAL_PREFIX: &str = "gateway:";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DeviceKey([u8; DEVICE_KEY_BYTES]);

impl DeviceKey {
    pub const LENGTH: usize = DEVICE_KEY_BYTES;

    pub fn new(bytes: [u8; DEVICE_KEY_BYTES]) -> Self {
        Self(bytes)
    }

    pub fn bytes(&self) -> &[u8; DEVICE_KEY_BYTES] {
        &self.0
    }

    pub fn hex(&self) -> String {
        lower_hex::encode(&self.0)
    }

    pub fn from_hex(text: &str) -> Option<Self> {
        lower_hex::decode(text).map(Self)
    }
}
