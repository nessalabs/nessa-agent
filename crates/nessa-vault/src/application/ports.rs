use crate::domain::{
    ChangePublication, DeviceKey, EntryName, Failure, Passphrase, RecoveryChange, RecoveryCode,
    RecoveryLock, RecoveryPublicKey, RecoveryPublication, Secret, Status, VaultKey,
};
/// The authenticated initiator; fields contain identifiers, never credentials.
#[derive(Clone, Debug)]
pub struct Caller {
    pub principal: String,
    pub credential: String,
}
/// Every consequential attempt names the actual before/after state and cause.
#[derive(Clone, Debug)]
pub struct AuditRecord {
    pub target: Option<EntryName>,
    pub operation: u64,
    pub lease: String,
    pub caller: Caller,
    pub action: &'static str,
    pub before: Status,
    pub after: Status,
    pub cause: &'static str,
    pub result: &'static str,
}
/// A bounded durable metadata journal that is writable while the vault is locked.
pub trait Audit: Send + Sync {
    fn record(&self, record: &AuditRecord) -> Result<(), Failure>;
}
/// Monotonic elapsed seconds for the waits after wrong passwords.
pub trait Clock: Send + Sync {
    fn seconds(&self) -> u64;
}
/// Injected cryptographic entropy; production uses the operating system source.
pub trait Entropy: Send + Sync {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), Failure>;
}
/// The key store of this computer, holding at most one key for this vault folder.
/// It never prompts: a locked or refusing store is `DeviceKeyUnavailable`.
pub trait DeviceKeyStore: Send + Sync {
    /// `None` only when the store answered that it holds no key.
    fn load(&self) -> Result<Option<DeviceKey>, Failure>;
    /// Called only after `load` found none, and followed by another `load`.
    fn save(&self, key: &DeviceKey) -> Result<(), Failure>;
}
/// Wrong passwords counted for the vault. `cleared` tells one run of tries from
/// the next, so a try from an earlier run is never given back to a later one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tries {
    pub wrong: u32,
    pub cleared: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TriesChange {
    /// Before a password is tried.
    Add,
    /// The try added as this count was never judged.
    GiveBack(Tries),
    /// The right password or code.
    Clear,
}
/// One encrypted repository; adapters own bounded IO and cryptographic formats.
/// Only the two `key_to_` calls and `keeps_device_keys` ask the key store, which
/// can stall, so they are made with nothing else held.
pub trait Repository: Send + Sync {
    fn configured(&self) -> Result<bool, Failure>;
    /// This computer's key, when the vault's password needs it to open.
    fn key_to_open(&self) -> Result<Option<DeviceKey>, Failure>;
    /// This computer's key, made if it has none, when `passphrase` needs it.
    fn key_to_lock(&self, passphrase: &Passphrase) -> Result<Option<DeviceKey>, Failure>;
    /// Refuses an existing vault, and a short password without a code or `device`.
    fn create(
        &self,
        passphrase: &Passphrase,
        device: Option<&DeviceKey>,
        code: Option<&RecoveryCode>,
        entries: &[(EntryName, Secret)],
    ) -> Result<VaultKey, Failure>;
    /// Only `WrongPassphrase` means the password was judged. `Busy` when the vault
    /// no longer needs the `device` key that was fetched for it.
    fn unlock(
        &self,
        passphrase: &Passphrase,
        device: Option<&DeviceKey>,
    ) -> Result<VaultKey, Failure>;
    fn unlock_with_code(&self, code: &RecoveryCode) -> Result<VaultKey, Failure>;
    /// Replace the password lock and the data key, preserving every entry. The
    /// caller seals shared key state before dispatch and never automatically retries.
    fn change_passphrase(
        &self,
        current_key: &VaultKey,
        new_passphrase: &Passphrase,
        device: Option<&DeviceKey>,
    ) -> ChangePublication;
    fn make_code(&self) -> Result<RecoveryCode, Failure>;
    /// Replace the recovery lock and the data key, keeping the password.
    fn change_recovery(&self, key: &VaultKey, change: RecoveryChange<'_>) -> RecoveryPublication;
    /// When the recovery lock was set, for display: it is read without a key, so
    /// whoever can write the file can choose it.
    fn recovery_set_at(&self) -> Result<Option<u64>, Failure>;
    /// The lock, once `key` proves nobody else wrote it.
    fn recovery(&self, key: &VaultKey) -> Result<Option<RecoveryLock>, Failure>;
    /// The account key is locked to `public_key`. Says whether that is this
    /// vault's code, which is the only time its mark is cleared.
    fn account_locked(
        &self,
        key: &VaultKey,
        public_key: &RecoveryPublicKey,
    ) -> Result<bool, Failure>;
    /// Whether this computer can keep the key a short password needs.
    fn keeps_device_keys(&self) -> bool;
    /// Kept across restarts for a vault with a short password.
    fn tries(&self) -> Result<Tries, Failure>;
    fn change_tries(&self, change: TriesChange) -> Result<Tries, Failure>;
    fn read(&self, key: &VaultKey, name: &EntryName) -> Result<Option<Secret>, Failure>;
    fn write(&self, key: &VaultKey, name: &EntryName, value: &[u8]) -> Result<(), Failure>;
    fn delete(&self, key: &VaultKey, name: &EntryName) -> Result<(), Failure>;
}

/// UTC observation time assigned by a durable adapter, not external-effect time.
pub trait ObservationClock: Send + Sync {
    fn unix_millis(&self) -> Result<u64, Failure>;
}
