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
    held: Mutex<bool>,
    asked: Condvar,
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
    /// Returns once a caller is held up by `Slow`.
    pub fn wait_until_asked(&self) {
        let held = self.held.lock().unwrap();
        drop(self.asked.wait_while(held, |held| !*held).unwrap());
    }
    fn answers(&self) -> Result<KeyStoreMood, Failure> {
        let mood = self.mood.lock().unwrap();
        *self.held.lock().unwrap() = *mood == KeyStoreMood::Slow;
        self.asked.notify_all();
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

/// The rest of `Repository` for a stand-in that only changes some answers.
#[macro_export]
macro_rules! passes_on_recovery {
    ($inner:ident) => {
        $crate::passes_on_locks!($inner);
        fn change_tries(
            &self,
            change: $crate::application::TriesChange,
        ) -> Result<$crate::application::Tries, $crate::domain::Failure> {
            self.$inner.change_tries(change)
        }
    };
}
/// `passes_on_recovery` for a stand-in that changes how tries are counted.
#[macro_export]
macro_rules! passes_on_locks {
    ($inner:ident) => {
        fn key_to_open(
            &self,
        ) -> Result<Option<$crate::domain::DeviceKey>, $crate::domain::Failure> {
            self.$inner.key_to_open()
        }
        fn key_to_lock(
            &self,
            passphrase: &$crate::domain::Passphrase,
        ) -> Result<Option<$crate::domain::DeviceKey>, $crate::domain::Failure> {
            self.$inner.key_to_lock(passphrase)
        }
        fn create(
            &self,
            passphrase: &$crate::domain::Passphrase,
            device: Option<&$crate::domain::DeviceKey>,
            code: Option<&$crate::domain::RecoveryCode>,
            entries: &[($crate::domain::EntryName, $crate::domain::Secret)],
        ) -> Result<$crate::domain::VaultKey, $crate::domain::Failure> {
            self.$inner.create(passphrase, device, code, entries)
        }
        fn unlock_with_code(
            &self,
            code: &$crate::domain::RecoveryCode,
        ) -> Result<$crate::domain::VaultKey, $crate::domain::Failure> {
            self.$inner.unlock_with_code(code)
        }
        fn make_code(&self) -> Result<$crate::domain::RecoveryCode, $crate::domain::Failure> {
            self.$inner.make_code()
        }
        fn change_recovery(
            &self,
            key: &$crate::domain::VaultKey,
            change: $crate::domain::RecoveryChange<'_>,
        ) -> $crate::domain::RecoveryPublication {
            self.$inner.change_recovery(key, change)
        }
        fn recovery_set_at(&self) -> Result<Option<u64>, $crate::domain::Failure> {
            self.$inner.recovery_set_at()
        }
        fn recovery(
            &self,
            key: &$crate::domain::VaultKey,
        ) -> Result<Option<$crate::domain::RecoveryLock>, $crate::domain::Failure> {
            self.$inner.recovery(key)
        }
        fn account_locked(
            &self,
            key: &$crate::domain::VaultKey,
            public_key: &$crate::domain::RecoveryPublicKey,
        ) -> Result<bool, $crate::domain::Failure> {
            self.$inner.account_locked(key, public_key)
        }
        fn keeps_device_keys(&self) -> bool {
            self.$inner.keeps_device_keys()
        }
        fn tries(&self) -> Result<$crate::application::Tries, $crate::domain::Failure> {
            self.$inner.tries()
        }
    };
}
