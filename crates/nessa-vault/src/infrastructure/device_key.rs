use crate::{
    application::DeviceKeyStore,
    domain::{DeviceKey, Failure},
};
use nessa_timer::Entropy;
use zeroize::Zeroizing;

pub struct NoDeviceKeys;
impl DeviceKeyStore for NoDeviceKeys {
    fn load(&self) -> Result<Option<DeviceKey>, Failure> {
        Err(Failure::DeviceKeyUnavailable)
    }
    fn save(&self, _: &DeviceKey) -> Result<(), Failure> {
        Err(Failure::DeviceKeyUnavailable)
    }
}

pub fn load_or_make(
    store: &dyn DeviceKeyStore,
    entropy: &dyn Entropy,
) -> Result<DeviceKey, Failure> {
    if let Some(saved) = store.load()? {
        return Ok(saved);
    }
    let mut id = [0; 16];
    entropy.fill(&mut id).map_err(|_| Failure::Unavailable)?;
    let mut key = Zeroizing::new([0; 32]);
    entropy
        .fill(key.as_mut())
        .map_err(|_| Failure::Unavailable)?;
    let made = DeviceKey::new(id, key);
    store.save(&made)?;
    match store.load()? {
        Some(saved) if saved.to_bytes() == made.to_bytes() => Ok(made),
        _ => Err(Failure::DeviceKeyUnavailable),
    }
}

pub(super) fn named(store: &dyn DeviceKeyStore, id: &[u8; 16]) -> Result<DeviceKey, Failure> {
    store
        .load()?
        .filter(|saved| &saved.id == id)
        .ok_or(Failure::DeviceKeyMissing)
}
