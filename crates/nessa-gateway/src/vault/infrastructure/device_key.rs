//! The computer's key store as the vault's keeper of one key.
use crate::secrets::SecretStore;
use nessa_vault::{
    application::DeviceKeyStore,
    domain::{DeviceKey, Failure},
};
use std::sync::Arc;

pub struct SecretDeviceKeys(Arc<dyn SecretStore>);
impl SecretDeviceKeys {
    pub fn new(entry: Arc<dyn SecretStore>) -> Self {
        Self(entry)
    }
}
impl DeviceKeyStore for SecretDeviceKeys {
    fn load(&self) -> Result<Option<DeviceKey>, Failure> {
        self.0
            .read()
            .map_err(|_| Failure::DeviceKeyUnavailable)?
            .map(|bytes| DeviceKey::from_bytes(&bytes))
            .transpose()
    }
    fn save(&self, key: &DeviceKey) -> Result<(), Failure> {
        self.0
            .write(key.to_bytes().as_ref())
            .map_err(|_| Failure::DeviceKeyUnavailable)
    }
}

#[cfg(test)]
#[path = "../../../tests/vault/device_key.rs"]
mod tests;
