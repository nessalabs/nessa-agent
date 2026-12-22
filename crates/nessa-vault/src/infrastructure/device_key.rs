use crate::{
    application::{DeviceKeyStore, Entropy},
    domain::{DeviceKey, Failure},
};
use zeroize::Zeroizing;

/// A computer without a key store. Only a password that opens the vault alone
/// is taken there.
pub struct NoDeviceKeys;
impl DeviceKeyStore for NoDeviceKeys {
    fn load(&self) -> Result<Option<DeviceKey>, Failure> {
        Err(Failure::DeviceKeyUnavailable)
    }
    fn save(&self, _: &DeviceKey) -> Result<(), Failure> {
        Err(Failure::DeviceKeyUnavailable)
    }
}

/// The saved key, or a new one once the store gives back what it was handed. A
/// saved key is never replaced. The caller holds the lock that makes this one step.
pub fn load_or_make(
    store: &dyn DeviceKeyStore,
    entropy: &dyn Entropy,
) -> Result<DeviceKey, Failure> {
    if let Some(saved) = store.load()? {
        return Ok(saved);
    }
    let mut id = [0; 16];
    entropy.fill(&mut id)?;
    let mut key = Zeroizing::new([0; 32]);
    entropy.fill(key.as_mut())?;
    let made = DeviceKey::new(id, key);
    store.save(&made)?;
    match store.load()? {
        Some(saved) if saved.to_bytes() == made.to_bytes() => Ok(made),
        _ => Err(Failure::DeviceKeyUnavailable),
    }
}

/// The key a vault names, and no other.
pub(super) fn named(store: &dyn DeviceKeyStore, id: &[u8; 16]) -> Result<DeviceKey, Failure> {
    store
        .load()?
        .filter(|saved| &saved.id == id)
        .ok_or(Failure::DeviceKeyMissing)
}
