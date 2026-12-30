use std::sync::Arc;

use nessa_timer::OsEntropy;
use nessa_vault::{
    application::{
        Audit, AuditRecord, Caller, Clock, Repository, SecretStore, SecretUnavailable, Vault,
        VaultSecret,
    },
    domain::{EntryName, Failure, Passphrase},
    infrastructure::EncryptedFileVault,
};

struct Stopped;
impl Clock for Stopped {
    fn seconds(&self) -> u64 {
        0
    }
}

struct NoAudit;
impl Audit for NoAudit {
    fn record(&self, _: &AuditRecord) -> Result<(), Failure> {
        Ok(())
    }
}

fn phrase() -> Passphrase {
    Passphrase::new("independent cobalt lantern orchard verification".into()).unwrap()
}

fn locked_vault(root: &tempfile::TempDir) -> Arc<Vault> {
    let file = Arc::new(EncryptedFileVault::new(
        root.path().join("vault"),
        Arc::new(OsEntropy),
    ));
    file.create(&phrase(), None, None, &[]).unwrap();
    Vault::new(file, Arc::new(NoAudit), Arc::new(Stopped))
}

fn secret(vault: &Arc<Vault>, name: &str) -> VaultSecret {
    VaultSecret::new(vault.clone(), EntryName::new(name).unwrap())
}

#[test]
fn a_named_secret_reaches_its_own_entry_only_while_the_vault_is_open() {
    let root = tempfile::tempdir().unwrap();
    let vault = locked_vault(&root);
    let voice = secret(&vault, "voice-key");
    let other = secret(&vault, "other-key");

    assert_eq!(voice.read(), Err(SecretUnavailable::Locked));
    assert_eq!(voice.write(b"early"), Err(SecretUnavailable::Locked));
    assert_eq!(voice.delete(), Err(SecretUnavailable::Locked));
    assert!(voice.was_ever_set_up());

    let mut owner = vault.session(
        "window".into(),
        Caller {
            principal: "owner".into(),
            credential: "device".into(),
        },
    );
    vault.unlock(&owner.lease(), phrase()).unwrap();

    assert_eq!(voice.read(), Ok(None));
    voice.write(b"kept").unwrap();
    other.write(b"another").unwrap();
    assert_eq!(voice.read().unwrap().unwrap().as_slice(), b"kept");
    voice.delete().unwrap();
    assert_eq!(voice.read(), Ok(None));
    assert_eq!(other.read().unwrap().unwrap().as_slice(), b"another");

    let opened = vault.unlocked_generation().unwrap();
    assert!(voice.write_in(opened, b"this time").is_ok());
    let kept = voice.read_in(opened).unwrap().unwrap();
    assert_eq!(kept.as_slice(), b"this time");
    assert_eq!(voice.read_in(opened + 1), Err(Failure::Locked));
    assert_eq!(voice.write_in(opened + 1, b"later"), Err(Failure::Locked));
    assert_eq!(voice.delete_in(opened + 1), Err(Failure::Locked));
    assert_eq!(voice.read().unwrap().unwrap().as_slice(), b"this time");
    voice.delete_in(opened).unwrap();
    assert_eq!(voice.read(), Ok(None));

    owner.close().unwrap();
    assert_eq!(other.read(), Err(SecretUnavailable::Locked));
}

#[test]
fn a_damaged_vault_is_told_apart_from_a_locked_one() {
    let root = tempfile::tempdir().unwrap();
    let vault = locked_vault(&root);
    let voice = secret(&vault, "voice-key");
    let owner = vault.session(
        "window".into(),
        Caller {
            principal: "owner".into(),
            credential: "device".into(),
        },
    );
    vault.unlock(&owner.lease(), phrase()).unwrap();
    voice.write(b"kept").unwrap();
    std::fs::write(root.path().join("vault/entries.enc"), b"damaged").unwrap();

    assert_eq!(voice.read(), Err(SecretUnavailable::Unavailable));
    assert_eq!(voice.write(b"new"), Err(SecretUnavailable::Unavailable));
    assert_eq!(voice.delete(), Err(SecretUnavailable::Unavailable));
}

#[test]
fn a_vault_nobody_set_up_says_so() {
    let root = tempfile::tempdir().unwrap();
    let file = EncryptedFileVault::new(root.path().join("vault"), Arc::new(OsEntropy));
    let vault = Vault::new(Arc::new(file), Arc::new(NoAudit), Arc::new(Stopped));
    let voice = secret(&vault, "voice-key");
    assert_eq!(voice.read(), Err(SecretUnavailable::Locked));
    assert!(!voice.was_ever_set_up());
}
