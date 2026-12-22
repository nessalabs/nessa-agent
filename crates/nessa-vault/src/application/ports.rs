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
pub trait Clock: Send + Sync {
    fn seconds(&self) -> u64;
}
/// Injected cryptographic entropy; production uses the operating system source.
pub trait Entropy: Send + Sync {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), Failure>;
}
pub trait DeviceKeyStore: Send + Sync {
    fn load(&self) -> Result<Option<DeviceKey>, Failure>;
    fn save(&self, key: &DeviceKey) -> Result<(), Failure>;
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tries {
    pub wrong: u32,
    pub cleared: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TriesChange {
    Add,
    GiveBack(Tries),
    Clear,
}
/// One encrypted repository; adapters own bounded IO and cryptographic formats.
pub trait Repository: Send + Sync {
    fn configured(&self) -> Result<bool, Failure>;
    fn key_to_open(&self) -> Result<Option<DeviceKey>, Failure>;
    fn key_to_lock(&self, passphrase: &Passphrase) -> Result<Option<DeviceKey>, Failure>;
    fn create(
        &self,
        passphrase: &Passphrase,
        device: Option<&DeviceKey>,
        code: Option<&RecoveryCode>,
        entries: &[(EntryName, Secret)],
    ) -> Result<VaultKey, Failure>;
    fn unlock(
        &self,
        passphrase: &Passphrase,
        device: Option<&DeviceKey>,
    ) -> Result<VaultKey, Failure>;
    fn unlock_with_code(&self, code: &RecoveryCode) -> Result<VaultKey, Failure>;
    fn change_passphrase(
        &self,
        current_key: &VaultKey,
        new_passphrase: &Passphrase,
        device: Option<&DeviceKey>,
    ) -> ChangePublication;
    fn make_code(&self) -> Result<RecoveryCode, Failure>;
    fn change_recovery(&self, key: &VaultKey, change: RecoveryChange<'_>) -> RecoveryPublication;
    fn recovery_set_at(&self) -> Result<Option<u64>, Failure>;
    fn recovery(&self, key: &VaultKey) -> Result<Option<RecoveryLock>, Failure>;
    fn account_locked(
        &self,
        key: &VaultKey,
        public_key: &RecoveryPublicKey,
    ) -> Result<bool, Failure>;
    fn keeps_device_keys(&self) -> bool;
    fn tries(&self) -> Result<Tries, Failure>;
    fn change_tries(&self, change: TriesChange) -> Result<Tries, Failure>;
    fn read(&self, key: &VaultKey, name: &EntryName) -> Result<Option<Secret>, Failure>;
    fn write(&self, key: &VaultKey, name: &EntryName, value: &[u8]) -> Result<(), Failure>;
    fn delete(&self, key: &VaultKey, name: &EntryName) -> Result<(), Failure>;
}

pub trait ObservationClock: Send + Sync {
    fn unix_millis(&self) -> Result<u64, Failure>;
}
