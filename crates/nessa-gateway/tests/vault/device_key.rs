use super::*;
use crate::secrets::KeychainSecret;
use nessa_vault::application::SecretUnavailable;
use nessa_vault::test_support::keeps_one_device_key;
use std::sync::Mutex;
use zeroize::Zeroizing;

#[derive(Default)]
struct Entry {
    bytes: Mutex<Option<Vec<u8>>>,
    refusal: Mutex<Option<SecretUnavailable>>,
}
impl Entry {
    fn answers(&self) -> Result<(), SecretUnavailable> {
        self.refusal.lock().unwrap().map_or(Ok(()), Err)
    }
}
impl SecretStore for Entry {
    fn read(&self) -> Result<Option<Zeroizing<Vec<u8>>>, SecretUnavailable> {
        self.answers()?;
        Ok(self.bytes.lock().unwrap().clone().map(Zeroizing::new))
    }
    fn write(&self, bytes: &[u8]) -> Result<(), SecretUnavailable> {
        self.answers()?;
        *self.bytes.lock().unwrap() = Some(bytes.to_vec());
        Ok(())
    }
    fn delete(&self) -> Result<(), SecretUnavailable> {
        *self.bytes.lock().unwrap() = None;
        Ok(())
    }
}

#[test]
fn an_entry_keeps_one_key() {
    let entry = Arc::new(Entry::default());
    keeps_one_device_key(
        &SecretDeviceKeys::new(entry.clone()),
        &SecretDeviceKeys::new(entry),
    );
}

#[test]
fn a_refusing_or_damaged_entry_is_never_an_empty_one() {
    let entry = Arc::new(Entry::default());
    let keys = SecretDeviceKeys::new(entry.clone());
    for refusal in [SecretUnavailable::Locked, SecretUnavailable::Unavailable] {
        *entry.refusal.lock().unwrap() = Some(refusal);
        assert!(matches!(keys.load(), Err(Failure::DeviceKeyUnavailable)));
    }
    *entry.refusal.lock().unwrap() = None;
    *entry.bytes.lock().unwrap() = Some(b"damaged".to_vec());
    assert!(matches!(keys.load(), Err(Failure::DeviceKeyUnavailable)));
}

#[test]
#[ignore = "writes and deletes a disposable native OS credential"]
fn native_store_keeps_one_key() {
    let root = tempfile::tempdir().unwrap();
    let entry = || Arc::new(KeychainSecret::new(root.path(), "vault-device-key").unwrap());
    struct Cleanup(Arc<KeychainSecret>);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = self.0.delete();
        }
    }
    let _cleanup = Cleanup(entry());
    keeps_one_device_key(
        &SecretDeviceKeys::new(entry()),
        &SecretDeviceKeys::new(entry()),
    );
}
