use super::*;
use crate::test_support::StandInDeviceKeys;

const SHORT: &str = "7391";
const LONG: &str = "cobalt orchard seven lanterns";

struct Wall;
impl ObservationClock for Wall {
    fn unix_millis(&self) -> Result<u64, Failure> {
        Ok(1)
    }
}
fn phrase(text: &str) -> Passphrase {
    Passphrase::new(text.into()).unwrap()
}
fn repository() -> (tempfile::TempDir, EncryptedFileVault) {
    let directory = tempfile::tempdir().unwrap();
    let vault = EncryptedFileVault::new(directory.path().join("vault"), Arc::new(OsEntropy))
        .with_recovery(Arc::new(StandInDeviceKeys::default()), Arc::new(Wall));
    (directory, vault)
}
fn opens(vault: &EncryptedFileVault, key: &VaultKey) -> bool {
    EncryptedFileVault::entries(&vault.required().unwrap(), &key.data).is_ok()
}

/// A key taken from an old copy of the file opens nothing written after a change.
#[test]
fn spec_vaultshort_003_every_change_makes_a_new_data_key() {
    let (_directory, vault) = repository();
    let codes = [
        vault.make_code().unwrap(),
        vault.make_code().unwrap(),
        vault.make_code().unwrap(),
    ];
    let mut old = vec![vault.create(&phrase(LONG), None, None, &[]).unwrap()];
    let mut changed = |key: VaultKey| {
        assert!(opens(&vault, &key));
        assert!(old.iter().all(|old| !opens(&vault, old)));
        old.push(VaultKey {
            data: key.data.clone(),
            password: None,
        });
        key
    };
    let persons = RecoveryKey::of(&codes[2]).unwrap().public_key;
    let mut key = vault.unlock(&phrase(LONG), None).unwrap();
    for change in [
        RecoveryChange::New(&codes[0]),
        RecoveryChange::New(&codes[1]),
        RecoveryChange::Shared(persons),
    ] {
        let RecoveryPublication::Committed(next) = vault.change_recovery(&key, change) else {
            panic!("the new lock must be saved")
        };
        key = changed(next);
    }
    for password in [SHORT, LONG] {
        let device = vault.key_to_lock(&phrase(password)).unwrap();
        let device = device.as_ref();
        assert_eq!(
            vault.change_passphrase(&key, &phrase(password), device),
            ChangePublication::Committed
        );
        key = changed(vault.unlock(&phrase(password), device).unwrap());
    }
}

#[test]
fn spec_vaultshort_004_two_vaults_share_no_data_key() {
    let (_directory, vault) = repository();
    let (_other_directory, other) = repository();
    let code = vault.make_code().unwrap();
    let device = vault.key_to_lock(&phrase(SHORT)).unwrap();
    let key = vault
        .create(&phrase(SHORT), device.as_ref(), Some(&code), &[])
        .unwrap();
    let device = other.key_to_lock(&phrase(SHORT)).unwrap();
    other
        .create(&phrase(SHORT), device.as_ref(), Some(&code), &[])
        .unwrap();
    assert!(opens(&vault, &key));
    assert!(!opens(&other, &key));
}
