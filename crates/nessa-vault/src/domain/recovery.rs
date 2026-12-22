use super::{Failure, VaultKey};
use nessa_vault_core::recovery_code;
use zeroize::Zeroizing;

/// A person's recovery code. Shown once, never stored and never formatted.
#[derive(Clone)]
pub struct RecoveryCode(Zeroizing<[u8; 16]>);
impl RecoveryCode {
    pub fn from_random(random: Zeroizing<[u8; 16]>) -> Self {
        Self(random)
    }
    /// Forgives case, spaces, dashes and look-alike letters.
    pub fn read(typed: &str) -> Result<Self, Failure> {
        recovery_code::read(typed)
            .map(|random| Self(Zeroizing::new(random)))
            .map_err(|_| Failure::RecoveryCodeMistyped)
    }
    /// The code as the person writes it down.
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

/// The half of the code's key pair that locks. It opens nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecoveryPublicKey(pub [u8; 32]);

/// What a vault says about its recovery lock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecoveryLock {
    pub public_key: RecoveryPublicKey,
    /// The account key is not known to be locked to this code yet.
    pub account_needs_locking: bool,
    pub set_at_unix_ms: u64,
}

pub enum RecoveryChange<'a> {
    /// A code made here and typed back. The account key must follow it.
    New(&'a RecoveryCode),
    /// The person's one code, set on another computer. Take its public half only
    /// from a record sealed with the account key or by an approving computer:
    /// whoever chooses it can open the vault.
    Shared(RecoveryPublicKey),
}

/// What the repository can prove about a changed recovery lock.
pub enum RecoveryPublication {
    Unchanged(Failure),
    /// The vault has a new data key, and this opens it.
    Committed(VaultKey),
    Uncertain,
}

/// A random key this computer's key store holds, named so that a vault can tell
/// its own key from another one.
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
    /// How a key store keeps it: the name, then the key.
    pub fn to_bytes(&self) -> Zeroizing<[u8; Self::BYTES]> {
        let mut bytes = Zeroizing::new([0; Self::BYTES]);
        bytes[..16].copy_from_slice(&self.id);
        bytes[16..].copy_from_slice(self.key.as_ref());
        bytes
    }
    /// Anything that is not exactly one key is refused, and never replaced.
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
