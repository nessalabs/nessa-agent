use nessa_timer::OsEntropy;
use nessa_vault::{
    application::Repository,
    domain::{EntryName, Failure, Passphrase},
    infrastructure::EncryptedFileVault,
};
use std::sync::Arc;
fn password() -> Passphrase {
    Passphrase::new("several words protect this local vault".into()).unwrap()
}
#[test]
fn corruption_and_a_second_setup_preserve_the_committed_vault() {
    let root = tempfile::tempdir().unwrap();
    let repository = EncryptedFileVault::new(root.path().join("vault"), Arc::new(OsEntropy));
    let key = repository.create(&password(), None, None, &[]).unwrap();
    let name = EntryName::new("inbox-key").unwrap();
    repository.write(&key, &name, b"secret").unwrap();
    let file = root.path().join("vault/entries.enc");
    let original = std::fs::read(&file).unwrap();
    assert!(matches!(
        repository.create(&password(), None, None, &[]),
        Err(Failure::AlreadyConfigured)
    ));
    assert_eq!(std::fs::read(&file).unwrap(), original);
    let mut damaged = original;
    *damaged.last_mut().unwrap() ^= 1;
    std::fs::write(&file, &damaged).unwrap();
    assert!(matches!(
        repository.unlock(&password(), None),
        Err(Failure::WrongPassphrase)
    ));
    assert_eq!(std::fs::read(&file).unwrap(), damaged);
    std::fs::write(&file, b"NESSAVAULT01").unwrap();
    assert!(matches!(
        repository.unlock(&password(), None),
        Err(Failure::Unavailable)
    ));
    assert_eq!(std::fs::read(&file).unwrap(), b"NESSAVAULT01");
}
#[test]
fn independent_repository_writers_keep_each_others_entries() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("vault");
    let repository = EncryptedFileVault::new(path.clone(), Arc::new(OsEntropy));
    repository.create(&password(), None, None, &[]).unwrap();
    let workers: Vec<_> = (0..4)
        .map(|i| {
            let path = path.clone();
            std::thread::spawn(move || {
                let repo = EncryptedFileVault::new(path, Arc::new(OsEntropy));
                let key = repo.unlock(&password(), None).unwrap();
                repo.write(
                    &key,
                    &EntryName::new(format!("entry-{i}")).unwrap(),
                    format!("secret-{i}").as_bytes(),
                )
                .unwrap();
            })
        })
        .collect();
    for worker in workers {
        worker.join().unwrap();
    }
    let key = repository.unlock(&password(), None).unwrap();
    for i in 0..4 {
        assert_eq!(
            repository
                .read(&key, &EntryName::new(format!("entry-{i}")).unwrap())
                .unwrap()
                .unwrap()
                .as_slice(),
            format!("secret-{i}").as_bytes()
        );
    }
}
#[test]
fn entry_and_passphrase_limits_are_enforced_before_storage() {
    assert!(matches!(
        Passphrase::new("123".into()),
        Err(Failure::PassphrasePolicy)
    ));
    assert!(matches!(
        Passphrase::new(" ".repeat(12)),
        Err(Failure::PassphrasePolicy)
    ));
    assert!(Passphrase::new("ä".repeat(12)).is_ok());
    assert!(matches!(
        Passphrase::new("a".repeat(1025)),
        Err(Failure::PassphrasePolicy)
    ));
    assert!(matches!(
        EntryName::new("../outside"),
        Err(Failure::InvalidEntry)
    ));
    let root = tempfile::tempdir().unwrap();
    let repository = EncryptedFileVault::new(root.path().join("vault"), Arc::new(OsEntropy));
    let key = repository.create(&password(), None, None, &[]).unwrap();
    assert_eq!(
        repository.write(
            &key,
            &EntryName::new("entry").unwrap(),
            &vec![0; nessa_vault::contract::MAXIMUM_ENTRY_BYTES + 1]
        ),
        Err(Failure::Capacity)
    );
    for i in 0..32 {
        repository
            .write(
                &key,
                &EntryName::new(format!("entry-{i}")).unwrap(),
                b"test",
            )
            .unwrap();
    }
    assert_eq!(
        repository.write(&key, &EntryName::new("too-many").unwrap(), b"test"),
        Err(Failure::Capacity)
    );
}

#[test]
fn format_one_remains_readable_with_its_original_kdf_profile() {
    use std::io::Write;
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("vault");
    nessa_local_storage::create_directory(&directory).unwrap();
    nessa_local_storage::open(
        &directory.join("entries.enc"),
        nessa_local_storage::OpenMode::CreateNew,
    )
    .unwrap()
    .write_all(include_bytes!("fixtures/format-one.enc"))
    .unwrap();
    let repository = EncryptedFileVault::new(directory, Arc::new(OsEntropy));
    let key = repository
        .unlock(
            &Passphrase::new("public vault format verification words".into()).unwrap(),
            None,
        )
        .unwrap();
    assert_eq!(
        repository
            .read(&key, &EntryName::new("example-secret").unwrap())
            .unwrap()
            .unwrap()
            .as_slice(),
        b"public fixture value"
    );
}
