use nessa_vault::application::SecretStore;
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
    fn asks_the_person(&self) -> bool {
        self.0.asks_the_person()
    }
}

#[cfg(test)]
#[path = "../../tests/local_vault/device_key.rs"]
mod tests;
