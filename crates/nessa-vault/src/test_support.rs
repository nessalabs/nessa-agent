//! A key store that can be told to misbehave, and what every key store must do.
use crate::{
    application::DeviceKeyStore,
    domain::{DeviceKey, Failure},
    infrastructure::{load_or_make, OsEntropy},
};
use std::sync::{Condvar, Mutex};
use zeroize::Zeroizing;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeyStoreMood {
    #[default]
    Working,
    /// No store, a locked one, or one that refuses this app.
    Refuses,
    /// Says it saved, and has nothing after.
    ForgetsSaves,
    /// Holds something that is not a key.
    Malformed,
    /// Answers nothing until the mood changes.
    Slow,
}
#[derive(Default)]
pub struct StandInDeviceKeys {
    mood: Mutex<KeyStoreMood>,
    changed: Condvar,
    saved: Mutex<Option<Zeroizing<Vec<u8>>>>,
}
impl StandInDeviceKeys {
    pub fn feels(&self, mood: KeyStoreMood) {
        *self.mood.lock().unwrap() = mood;
        self.changed.notify_all();
    }
    /// The store lost everything, as after a new user account.
    pub fn wipe(&self) {
        *self.saved.lock().unwrap() = None;
    }
    pub fn saved(&self) -> Option<Zeroizing<Vec<u8>>> {
        self.saved.lock().unwrap().clone()
    }
    fn answers(&self) -> Result<KeyStoreMood, Failure> {
        let mood = self.mood.lock().unwrap();
        let mood = *self
            .changed
            .wait_while(mood, |mood| *mood == KeyStoreMood::Slow)
            .unwrap();
        if mood == KeyStoreMood::Refuses {
            Err(Failure::DeviceKeyUnavailable)
        } else {
            Ok(mood)
        }
    }
}
impl DeviceKeyStore for StandInDeviceKeys {
    fn load(&self) -> Result<Option<DeviceKey>, Failure> {
        if self.answers()? == KeyStoreMood::Malformed {
            return DeviceKey::from_bytes(b"not a key").map(Some);
        }
        self.saved()
            .map(|bytes| DeviceKey::from_bytes(&bytes))
            .transpose()
    }
    fn save(&self, key: &DeviceKey) -> Result<(), Failure> {
        if self.answers()? != KeyStoreMood::ForgetsSaves {
            *self.saved.lock().unwrap() = Some(Zeroizing::new(key.to_bytes().to_vec()));
        }
        Ok(())
    }
}

/// Holds for every key store that starts empty. `reopened` is a second handle on
/// the same store.
pub fn keeps_one_device_key(store: &dyn DeviceKeyStore, reopened: &dyn DeviceKeyStore) {
    assert!(store.load().unwrap().is_none());
    let made = load_or_make(store, &OsEntropy).unwrap().to_bytes();
    assert_eq!(*reopened.load().unwrap().unwrap().to_bytes(), *made);
    assert_eq!(
        *load_or_make(reopened, &OsEntropy).unwrap().to_bytes(),
        *made
    );
}
