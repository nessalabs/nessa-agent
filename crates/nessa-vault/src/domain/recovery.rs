use super::{Failure, VaultKey};
use nessa_vault_core::recovery_code;
use zeroize::Zeroizing;

#[derive(Clone)]
pub struct RecoveryCode(Zeroizing<[u8; 16]>);
impl RecoveryCode {
    pub fn from_random(random: Zeroizing<[u8; 16]>) -> Self {
        Self(random)
    }
    pub fn read(typed: &str) -> Result<Self, Failure> {
        recovery_code::read(typed)
            .map(|random| Self(Zeroizing::new(random)))
            .map_err(|_| Failure::RecoveryCodeMistyped)
    }
    pub fn written(&self) -> Zeroizing<String> {
        let letters = Zeroizing::new(recovery_code::write(&self.0));
        Zeroizing::new(letters.iter().map(|letter| char::from(*letter)).collect())
    }
    pub(crate) fn bytes(&self) -> &[u8; 16] {
        &self.0
    }
    pub(crate) fn is(&self, other: &Self) -> bool {
        self.0
            .iter()
            .zip(other.0.iter())
            .fold(0, |differs, (one, two)| differs | (one ^ two))
            == 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecoveryPublicKey {
    pub sealing: [u8; 32],
    pub approver: [u8; 32],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecoveryLock {
    pub public_key: RecoveryPublicKey,
    pub account_needs_locking: bool,
    pub set_at_unix_ms: u64,
}

pub enum RecoveryChange<'a> {
    New(&'a RecoveryCode),
    Shared(RecoveryPublicKey),
}

pub enum RecoveryPublication {
    Unchanged(Failure),
    Committed(VaultKey),
    Uncertain,
}

#[derive(Clone)]
pub struct DeviceKey {
    pub(crate) id: [u8; 16],
    pub(crate) key: Zeroizing<[u8; 32]>,
}
impl DeviceKey {
    pub const BYTES: usize = 48;
    pub fn new(id: [u8; 16], key: Zeroizing<[u8; 32]>) -> Self {
        Self { id, key }
    }
    pub fn to_bytes(&self) -> Zeroizing<[u8; Self::BYTES]> {
        let mut bytes = Zeroizing::new([0; Self::BYTES]);
        bytes[..16].copy_from_slice(&self.id);
        bytes[16..].copy_from_slice(self.key.as_ref());
        bytes
    }
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Failure> {
        let bytes: &[u8; Self::BYTES] = bytes
            .try_into()
            .map_err(|_| Failure::DeviceKeyUnavailable)?;
        let mut id = [0; 16];
        id.copy_from_slice(&bytes[..16]);
        let mut key = Zeroizing::new([0; 32]);
        key.copy_from_slice(&bytes[16..]);
        Ok(Self { id, key })
    }
}
