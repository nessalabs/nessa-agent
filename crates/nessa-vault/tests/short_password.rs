use nessa_vault::{
    application::{
        Audit, AuditRecord, Caller, Clock, Entropy, Lease, ObservationClock, Repository, Session,
        Tries, TriesChange, Vault,
    },
    domain::{
        ChangePublication, DeviceKey, EntryName, Failure, Passphrase, RecoveryCode,
        RecoveryPublicKey, Secret, Status, VaultKey,
    },
    infrastructure::{
        load_or_make, EncryptedFileVault, FileAudit, FilePublication, NativeFilePublication,
        OsEntropy, RecoveryKey,
    },
    test_support::{keeps_one_device_key, KeyStoreMood, StandInDeviceKeys},
};
use std::{
    path::Path,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
};

const SHORT: &str = "7391";
const EARLIER: &str = "public vault format verification words";
const OTHER_SHORT: &str = "8046";
const LONG: &str = "cobalt orchard seven lanterns";

struct Time(AtomicU64);
impl Clock for Time {
    fn seconds(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}
struct Wall;
impl ObservationClock for Wall {
    fn unix_millis(&self) -> Result<u64, Failure> {
        Ok(1_790_000_000_000)
    }
}
#[derive(Default)]
struct UncertainReplace(AtomicBool);
impl FilePublication for UncertainReplace {
    fn prepare(
        &self,
        directory: &Path,
        bytes: &[u8],
    ) -> Result<nessa_local_storage::PrivateTempFile, Failure> {
        NativeFilePublication.prepare(directory, bytes)
    }
    fn replace(
        &self,
        temporary: nessa_local_storage::PrivateTempFile,
        destination: &Path,
    ) -> Result<(), Failure> {
        NativeFilePublication.replace(temporary, destination)
    }
    fn publish_new(
        &self,
        temporary: nessa_local_storage::PrivateTempFile,
        destination: &Path,
    ) -> Result<(), Failure> {
        NativeFilePublication.publish_new(temporary, destination)
    }
    fn sync(&self, directory: &Path) -> Result<(), Failure> {
        if self.0.load(Ordering::SeqCst) {
            return Err(Failure::Unavailable);
        }
        NativeFilePublication.sync(directory)
    }
}

struct Computer {
    directory: tempfile::TempDir,
    keys: Arc<StandInDeviceKeys>,
    publication: Arc<UncertainReplace>,
    clock: Arc<Time>,
    vault: Arc<Vault>,
}
impl Computer {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let keys = Arc::new(StandInDeviceKeys::default());
        let publication = Arc::new(UncertainReplace::default());
        let clock = Arc::new(Time(AtomicU64::new(0)));
        let vault = Self::start(directory.path(), &keys, &publication, &clock);
        Self {
            directory,
            keys,
            publication,
            clock,
            vault,
        }
    }
    fn start(
        directory: &Path,
        keys: &Arc<StandInDeviceKeys>,
        publication: &Arc<UncertainReplace>,
        clock: &Arc<Time>,
    ) -> Arc<Vault> {
        Vault::new(
            Arc::new(
                EncryptedFileVault::with_publication(
                    directory.join("vault"),
                    Arc::new(OsEntropy),
                    publication.clone(),
                )
                .with_recovery(keys.clone(), Arc::new(Wall)),
            ),
            Arc::new(FileAudit::new(directory.join("audit"), Arc::new(Wall))),
            clock.clone(),
        )
    }
    fn restart(&mut self) {
        self.clock = Arc::new(Time(AtomicU64::new(0)));
        self.vault = Self::start(
            self.directory.path(),
            &self.keys,
            &self.publication,
            &self.clock,
        );
    }
    fn copied(&self) -> Self {
        let other = Self::new();
        nessa_local_storage::create_directory(&other.directory.path().join("vault")).unwrap();
        for file in ["entries.enc", "tries.json"] {
            other.put(file, &self.bytes(file));
        }
        other
    }
    fn bytes(&self, file: &str) -> Vec<u8> {
        std::fs::read(self.directory.path().join("vault").join(file)).unwrap()
    }
    fn put(&self, file: &str, bytes: &[u8]) {
        use std::io::Write;
        let path = self.directory.path().join("vault").join(file);
        let _ = std::fs::remove_file(&path);
        nessa_local_storage::open(&path, nessa_local_storage::OpenMode::CreateNew)
            .unwrap()
            .write_all(bytes)
            .unwrap();
    }
    fn connect(&self, name: &str) -> Session {
        static CONNECTIONS: AtomicU64 = AtomicU64::new(0);
        self.vault.session(
            format!("{name}-{}", CONNECTIONS.fetch_add(1, Ordering::SeqCst)),
            Caller {
                principal: "owner".into(),
                credential: name.into(),
            },
        )
    }
    fn code(&self, session: &Session) -> RecoveryCode {
        let made = self.vault.make_recovery_code(&session.lease()).unwrap();
        let typed = RecoveryCode::read(&made.written().to_lowercase()).unwrap();
        self.vault
            .confirm_recovery_code(&session.lease(), &typed)
            .unwrap();
        made
    }
    fn set_up(password: &str) -> (Self, Session, RecoveryCode) {
        let computer = Self::new();
        let session = computer.connect("window");
        let code = computer.code(&session);
        computer
            .vault
            .create(&session.lease(), phrase(password), &secrets())
            .unwrap();
        (computer, session, code)
    }
    fn open(&self, session: &Session, password: &str) -> Result<Status, Failure> {
        self.vault.unlock(&session.lease(), phrase(password))
    }
    fn holds_the_secret(&self) {
        let secret = self.vault.read(&entry()).unwrap().unwrap();
        assert_eq!(secret.as_slice(), b"kept");
    }
    fn records(&self) -> String {
        std::fs::read_to_string(self.directory.path().join("audit/events.json")).unwrap()
    }
}
fn phrase(text: &str) -> Passphrase {
    Passphrase::new(text.into()).unwrap()
}
fn entry() -> EntryName {
    EntryName::new("github-sign-in").unwrap()
}
fn secrets() -> [(EntryName, Secret); 1] {
    [(entry(), Secret::new(b"kept".to_vec()))]
}

#[test]
fn spec_vaultshort_001_unlock_floor() {
    assert!(Passphrase::new("123".into()).is_err());
    assert!(Passphrase::new("1234".into()).is_ok());
    assert!(Passphrase::new("    ".into()).is_err());
}

#[test]
fn spec_vaultshort_003_a_short_password_opens_here_after_a_restart() {
    let (mut computer, session, _) = Computer::set_up(SHORT);
    computer.holds_the_secret();
    drop(session);
    computer.restart();
    let session = computer.connect("window");
    assert_eq!(computer.open(&session, SHORT), Ok(Status::Unlocked));
    computer.holds_the_secret();
    computer.vault.write(&entry(), b"kept too").unwrap();
    computer.vault.lock(&session.lease()).unwrap();
    assert_eq!(computer.open(&session, SHORT), Ok(Status::Unlocked));
    assert_eq!(
        computer.vault.read(&entry()).unwrap().unwrap().as_slice(),
        b"kept too"
    );
}

#[test]
fn spec_vaultshort_004_copied_file() {
    let (computer, _session, _) = Computer::set_up(SHORT);
    let thief = computer.copied();
    let session = thief.connect("thief");
    for _ in 0..8 {
        assert_eq!(thief.open(&session, SHORT), Err(Failure::DeviceKeyMissing));
    }
    assert_eq!(thief.vault.standing().unwrap().retry_after_seconds, 0);
    let own = load_or_make(thief.keys.as_ref(), &OsEntropy).unwrap();
    assert_eq!(thief.open(&session, SHORT), Err(Failure::DeviceKeyMissing));
    assert_ne!(
        own.to_bytes().to_vec(),
        computer.keys.saved().unwrap().to_vec()
    );
    let mut renamed = computer.keys.saved().unwrap().to_vec();
    renamed[16..].copy_from_slice(&own.to_bytes()[16..]);
    thief.keys.wipe();
    nessa_vault::application::DeviceKeyStore::save(
        thief.keys.as_ref(),
        &nessa_vault::domain::DeviceKey::from_bytes(&renamed).unwrap(),
    )
    .unwrap();
    assert_eq!(thief.open(&session, SHORT), Err(Failure::WrongPassphrase));
}

#[test]
fn spec_vaultshort_004_key_store_lost() {
    let (computer, session, code) = Computer::set_up(SHORT);
    computer.vault.lock(&session.lease()).unwrap();
    computer.keys.wipe();
    assert_eq!(
        computer.open(&session, SHORT),
        Err(Failure::DeviceKeyMissing)
    );
    assert_eq!(
        computer.vault.unlock_with_code(&session.lease(), code),
        Ok(Status::Unlocked)
    );
    let changed = computer
        .vault
        .change_passphrase(&session.lease(), phrase(OTHER_SHORT))
        .unwrap();
    assert_eq!(changed.publication(), ChangePublication::Committed);
    assert_eq!(computer.open(&session, OTHER_SHORT), Ok(Status::Unlocked));
    computer.holds_the_secret();
}

#[test]
fn spec_vaultshort_004_key_store_refuses() {
    let (computer, session, _) = Computer::set_up(SHORT);
    computer.vault.lock(&session.lease()).unwrap();
    for mood in [KeyStoreMood::Refuses, KeyStoreMood::Malformed] {
        computer.keys.feels(mood);
        assert!(!computer.vault.takes_short_password());
        for _ in 0..6 {
            assert_eq!(
                computer.open(&session, SHORT),
                Err(Failure::DeviceKeyUnavailable)
            );
        }
    }
    computer.keys.feels(KeyStoreMood::Slow);
    std::thread::scope(|scope| {
        let opening = scope.spawn(|| computer.open(&session, SHORT));
        while computer.vault.lock(&computer.connect("other").lease()) != Err(Failure::SessionOwned)
        {
            std::thread::yield_now();
        }
        computer.keys.feels(KeyStoreMood::Working);
        assert_eq!(opening.join().unwrap(), Ok(Status::Unlocked));
    });
}

#[test]
fn spec_vaultshort_004_key_save_not_kept() {
    let computer = Computer::new();
    let session = computer.connect("window");
    computer.code(&session);
    computer.keys.feels(KeyStoreMood::ForgetsSaves);
    assert_eq!(
        computer
            .vault
            .create(&session.lease(), phrase(SHORT), &secrets()),
        Err(Failure::DeviceKeyUnavailable)
    );
    assert_eq!(computer.vault.status(), Ok(Status::Unconfigured));
    assert!(computer.records().contains("device_key_unavailable"));
    computer.keys.feels(KeyStoreMood::Working);
    assert_eq!(
        computer
            .vault
            .create(&session.lease(), phrase(SHORT), &secrets()),
        Ok(Status::Unlocked)
    );
}

#[test]
fn a_password_change_the_key_store_refuses_is_recorded_and_changes_nothing() {
    let (computer, session, _) = Computer::set_up(LONG);
    for mood in [KeyStoreMood::Refuses, KeyStoreMood::ForgetsSaves] {
        computer.keys.feels(mood);
        let before = computer.records().matches("device_key_refused").count();
        assert_eq!(
            computer
                .vault
                .change_passphrase(&session.lease(), phrase(SHORT))
                .map(|receipt| receipt.publication()),
            Err(Failure::DeviceKeyUnavailable)
        );
        assert_eq!(
            computer.records().matches("device_key_refused").count(),
            before + 1
        );
        assert_eq!(computer.vault.status(), Ok(Status::Unlocked));
    }
    computer.vault.lock(&session.lease()).unwrap();
    assert_eq!(computer.open(&session, LONG), Ok(Status::Unlocked));
}

#[test]
fn spec_vaultshort_004_the_stand_in_keeps_the_key_store_contract() {
    let store = StandInDeviceKeys::default();
    keeps_one_device_key(&store, &store);
}

#[test]
fn spec_vaultshort_005_no_code() {
    let computer = Computer::new();
    let session = computer.connect("window");
    let lease = session.lease();
    let create = |password| computer.vault.create(&lease, phrase(password), &secrets());
    assert_eq!(create(SHORT), Err(Failure::RecoveryCodeNeeded));
    computer.vault.make_recovery_code(&lease).unwrap();
    assert_eq!(create(SHORT), Err(Failure::RecoveryCodeNeeded));
    let stranger = RecoveryCode::from_random([7; 16].into());
    assert_eq!(
        computer.vault.confirm_recovery_code(&lease, &stranger),
        Err(Failure::WrongRecoveryCode)
    );
    assert_eq!(create(SHORT), Err(Failure::RecoveryCodeNeeded));
    assert_eq!(create("1234"), Err(Failure::PassphrasePolicy));
    assert_eq!(computer.vault.status(), Ok(Status::Unconfigured));
    assert!(computer.keys.saved().is_none());
    create(LONG).unwrap();
    assert_eq!(
        computer.vault.change_passphrase(&lease, phrase(SHORT)),
        Err(Failure::RecoveryCodeNeeded)
    );
    assert_eq!(computer.vault.status(), Ok(Status::Unlocked));
}

#[test]
fn spec_vaultshort_005_no_key_store() {
    let computer = Computer::new();
    computer.keys.feels(KeyStoreMood::Refuses);
    let session = computer.connect("window");
    computer.code(&session);
    let create = |password| {
        computer
            .vault
            .create(&session.lease(), phrase(password), &secrets())
    };
    assert_eq!(create(SHORT), Err(Failure::DeviceKeyUnavailable));
    assert_eq!(computer.vault.status(), Ok(Status::Unconfigured));
    assert_eq!(create(LONG), Ok(Status::Unlocked));
    let changed = computer
        .vault
        .change_passphrase(&session.lease(), phrase(SHORT));
    assert_eq!(changed, Err(Failure::DeviceKeyUnavailable));
    assert_eq!(computer.vault.status(), Ok(Status::Unlocked));
}

fn wrong(computer: &Computer, session: &Session, times: usize) {
    for _ in 0..times {
        assert_eq!(
            computer.open(session, OTHER_SHORT),
            Err(Failure::WrongPassphrase)
        );
    }
}

#[test]
fn spec_vaultshort_007_waits_survive_restart() {
    let (mut computer, session, _) = Computer::set_up(SHORT);
    computer.vault.lock(&session.lease()).unwrap();
    wrong(&computer, &session, 4);
    drop(session);
    computer.restart();
    let session = computer.connect("window");
    assert_eq!(computer.vault.standing().unwrap().retry_after_seconds, 0);
    wrong(&computer, &session, 1);
    assert_eq!(computer.vault.standing().unwrap().retry_after_seconds, 30);
    computer.clock.0.store(30, Ordering::SeqCst);
    wrong(&computer, &session, 1);
    drop(session);
    computer.restart();
    let session = computer.connect("window");
    assert_eq!(computer.open(&session, SHORT), Err(Failure::Cooldown));
    assert_eq!(computer.vault.standing().unwrap().retry_after_seconds, 60);
    computer.clock.0.store(59, Ordering::SeqCst);
    assert_eq!(computer.open(&session, SHORT), Err(Failure::Cooldown));
    computer.clock.0.store(60, Ordering::SeqCst);
    assert_eq!(computer.open(&session, SHORT), Ok(Status::Unlocked));
}

#[test]
fn spec_vaultshort_007_right_password_resets() {
    let (mut computer, session, _) = Computer::set_up(SHORT);
    computer.vault.lock(&session.lease()).unwrap();
    for _ in 0..2 {
        wrong(&computer, &session, 4);
        assert_eq!(computer.open(&session, SHORT), Ok(Status::Unlocked));
        computer.vault.lock(&session.lease()).unwrap();
    }
    drop(session);
    computer.restart();
    let session = computer.connect("window");
    wrong(&computer, &session, 4);
}

#[test]
fn spec_vaultshort_007_count_missing() {
    let (mut computer, session, _) = Computer::set_up(SHORT);
    drop(session);
    let tries = computer.directory.path().join("vault/tries.json");
    std::fs::remove_file(&tries).unwrap();
    computer.restart();
    let session = computer.connect("window");
    assert_eq!(computer.open(&session, SHORT), Err(Failure::Cooldown));
    computer.put("tries.json", b"{\"wrong\":-1}");
    computer.restart();
    assert_eq!(computer.vault.standing().unwrap().retry_after_seconds, 3600);
    let session = computer.connect("window");
    computer.clock.0.store(3600, Ordering::SeqCst);
    assert_eq!(computer.open(&session, SHORT), Ok(Status::Unlocked));
}

#[test]
fn spec_vaultshort_007_unjudged_try_given_back() {
    let (mut computer, session, _) = Computer::set_up(SHORT);
    computer.vault.lock(&session.lease()).unwrap();
    wrong(&computer, &session, 4);
    computer.keys.feels(KeyStoreMood::Refuses);
    for _ in 0..3 {
        assert_eq!(
            computer.open(&session, SHORT),
            Err(Failure::DeviceKeyUnavailable)
        );
    }
    computer.keys.feels(KeyStoreMood::Working);
    drop(session);
    computer.restart();
    assert_eq!(computer.vault.standing().unwrap().retry_after_seconds, 0);
    let session = computer.connect("window");
    wrong(&computer, &session, 1);
    assert_eq!(computer.open(&session, SHORT), Err(Failure::Cooldown));
}

#[test]
fn spec_vaultshort_007_processes_share_the_count() {
    let (computer, session, _) = Computer::set_up(SHORT);
    computer.vault.lock(&session.lease()).unwrap();
    let mut command = Computer::new();
    let own = std::mem::replace(&mut command.directory, tempfile::tempdir().unwrap());
    drop(own);
    let vault = Computer::start(
        computer.directory.path(),
        &computer.keys,
        &computer.publication,
        &command.clock,
    );
    let other = vault.session(
        "command".into(),
        Caller {
            principal: "owner".into(),
            credential: "command".into(),
        },
    );
    wrong(&computer, &session, 3);
    for _ in 0..2 {
        assert_eq!(
            vault.unlock(&other.lease(), phrase(OTHER_SHORT)),
            Err(Failure::WrongPassphrase)
        );
    }
    assert_eq!(computer.open(&session, SHORT), Err(Failure::Cooldown));
    command.clock.0.store(30, Ordering::SeqCst);
    assert_eq!(
        vault.unlock(&other.lease(), phrase(SHORT)),
        Ok(Status::Unlocked)
    );
    assert_eq!(computer.open(&session, SHORT), Ok(Status::Unlocked));
}

#[test]
fn spec_vaultshort_007_setup_keeps_the_count() {
    let (computer, session, _) = Computer::set_up(SHORT);
    computer.vault.lock(&session.lease()).unwrap();
    let phone = computer.connect("phone");
    wrong(&computer, &session, 4);
    for password in [LONG, SHORT] {
        assert!(computer
            .vault
            .create(&phone.lease(), phrase(password), &[])
            .is_err());
    }
    wrong(&computer, &session, 1);
    assert_eq!(computer.open(&phone, SHORT), Err(Failure::Cooldown));
}

#[test]
fn spec_vaultshort_008_published_vectors() {
    #[derive(serde::Deserialize)]
    struct Vector {
        random: String,
        code: String,
        private_key: String,
        public_key: String,
        approver: String,
        signature_of_nessa: String,
    }
    let vectors: Vec<Vector> = serde_json::from_str(include_str!(
        "../../../protocol/fixtures/recovery-code.json"
    ))
    .unwrap();
    assert!(vectors.len() >= 3);
    let hex = |bytes: &[u8]| -> String { bytes.iter().map(|b| format!("{b:02x}")).collect() };
    for vector in vectors {
        let random: Vec<u8> = (0..16)
            .map(|at| u8::from_str_radix(&vector.random[at * 2..at * 2 + 2], 16).unwrap())
            .collect();
        let code = RecoveryCode::from_random(<[u8; 16]>::try_from(random).unwrap().into());
        assert_eq!(*code.written(), vector.code);
        let read = RecoveryCode::read(&vector.code).unwrap();
        let key = RecoveryKey::of(&read).unwrap();
        assert_eq!(hex(key.private_key()), vector.private_key);
        assert_eq!(hex(&key.public_key.sealing), vector.public_key);
        assert_eq!(hex(&key.public_key.approver), vector.approver);
        assert_eq!(
            hex(&key.approve(b"nessa").unwrap()),
            vector.signature_of_nessa
        );
    }
}

#[test]
fn spec_vaultshort_009_opens_on_another_computer() {
    let (computer, _session, code) = Computer::set_up(SHORT);
    let other = computer.copied();
    let session = other.connect("window");
    assert_eq!(
        other
            .vault
            .unlock_with_code(&session.lease(), RecoveryCode::from_random([9; 16].into())),
        Err(Failure::WrongRecoveryCode)
    );
    assert_eq!(
        other.vault.unlock_with_code(&session.lease(), code),
        Ok(Status::Unlocked)
    );
    other.holds_the_secret();
}

#[test]
fn spec_vaultshort_009_opens_during_a_wait() {
    let (computer, session, code) = Computer::set_up(SHORT);
    computer.vault.lock(&session.lease()).unwrap();
    wrong(&computer, &session, 5);
    for _ in 0..10 {
        assert_eq!(
            computer
                .vault
                .unlock_with_code(&session.lease(), RecoveryCode::from_random([9; 16].into())),
            Err(Failure::WrongRecoveryCode)
        );
    }
    assert_eq!(computer.open(&session, SHORT), Err(Failure::Cooldown));
    assert_eq!(computer.vault.standing().unwrap().retry_after_seconds, 30);
    assert_eq!(
        computer.vault.unlock_with_code(&session.lease(), code),
        Ok(Status::Unlocked)
    );
    computer.vault.lock(&session.lease()).unwrap();
    wrong(&computer, &session, 4);
}

#[test]
fn spec_vaultshort_009_password_first() {
    let (computer, session, code) = Computer::set_up(SHORT);
    let lease = session.lease();
    computer.vault.lock(&lease).unwrap();
    computer.vault.unlock_with_code(&lease, code).unwrap();
    assert!(matches!(
        computer.vault.make_recovery_code(&lease),
        Err(Failure::PasswordChangeNeeded)
    ));
    computer
        .vault
        .change_passphrase(&lease, phrase(LONG))
        .unwrap();
    computer.open(&session, LONG).unwrap();
    computer.code(&session);
}

#[test]
fn spec_vaultshort_003_a_made_code_is_forgotten_with_the_lock_or_the_connection() {
    let (computer, session, _) = Computer::set_up(SHORT);
    let lease = session.lease();
    let made = computer.vault.make_recovery_code(&lease).unwrap();
    computer.vault.lock(&lease).unwrap();
    assert_eq!(
        computer.vault.unlock_with_code(&lease, made.clone()),
        Err(Failure::WrongRecoveryCode)
    );
    computer.open(&session, SHORT).unwrap();
    assert_eq!(
        computer.vault.confirm_recovery_code(&lease, &made),
        Err(Failure::RecoveryCodeNeeded)
    );
    let empty = Computer::new();
    let first = empty.connect("first");
    empty.code(&first);
    drop(first);
    let second = empty.connect("second");
    assert_eq!(
        empty
            .vault
            .create(&second.lease(), phrase(SHORT), &secrets()),
        Err(Failure::RecoveryCodeNeeded)
    );
    let stranger = computer.connect("stranger");
    assert!(matches!(
        computer.vault.make_recovery_code(&stranger.lease()),
        Err(Failure::SessionOwned)
    ));
}

#[test]
fn spec_vaultshort_003_a_new_code_retires_the_old_one() {
    let (computer, session, old) = Computer::set_up(SHORT);
    let before = computer.bytes("entries.enc");
    let new = computer.code(&session);
    computer.vault.write(&entry(), b"after").unwrap();
    computer.vault.lock(&session.lease()).unwrap();
    let after = computer.bytes("entries.enc");
    assert_eq!(
        computer
            .vault
            .unlock_with_code(&session.lease(), old.clone()),
        Err(Failure::WrongRecoveryCode)
    );
    assert_eq!(computer.open(&session, SHORT), Ok(Status::Unlocked));
    computer.vault.lock(&session.lease()).unwrap();
    computer
        .vault
        .unlock_with_code(&session.lease(), new)
        .unwrap();
    computer.vault.lock(&session.lease()).unwrap();
    let header = 270;
    let mut mixed = before[..header].to_vec();
    mixed.extend_from_slice(&after[header..]);
    computer.put("entries.enc", &mixed);
    assert_eq!(
        computer.vault.unlock_with_code(&session.lease(), old),
        Err(Failure::Unavailable)
    );
}

#[test]
fn spec_vaultshort_010_the_mark_follows_the_account() {
    let (computer, session, code) = Computer::set_up(LONG);
    let lease = session.lease();
    let lock = computer.vault.recovery().unwrap().unwrap();
    assert_eq!(lock.public_key, RecoveryKey::of(&code).unwrap().public_key);
    assert!(lock.account_needs_locking);
    assert_eq!(lock.set_at_unix_ms, 1_790_000_000_000);
    let persons = RecoveryCode::from_random([5; 16].into());
    let persons_key = RecoveryKey::of(&persons).unwrap().public_key;
    let needs = || {
        computer
            .vault
            .recovery()
            .unwrap()
            .unwrap()
            .account_needs_locking
    };
    let opened = computer.vault.unlocked_generation().unwrap();
    assert_eq!(computer.vault.account_locked(&persons_key), Ok(false));
    assert!(needs());
    assert_eq!(computer.vault.account_locked(&lock.public_key), Ok(true));
    assert!(!needs());
    computer
        .vault
        .use_persons_code(&lease, opened, persons_key)
        .unwrap();
    assert!(!needs());
    let second = computer.code(&session);
    assert!(needs());
    assert_eq!(
        computer
            .vault
            .use_persons_code(&lease, opened + 1, persons_key),
        Err(Failure::Locked)
    );
    assert!(needs());
    computer
        .vault
        .use_persons_code(&lease, opened, persons_key)
        .unwrap();
    assert!(needs());
    assert_eq!(
        computer.vault.account_locked(&RecoveryPublicKey {
            sealing: [1; 32],
            approver: [1; 32]
        }),
        Ok(false)
    );
    computer.vault.lock(&lease).unwrap();
    assert_eq!(
        computer.vault.unlock_with_code(&lease, second),
        Err(Failure::WrongRecoveryCode)
    );
    computer.vault.unlock_with_code(&lease, persons).unwrap();
    computer.holds_the_secret();
}

fn earlier(fixture: &[u8]) -> Computer {
    let computer = Computer::new();
    nessa_local_storage::create_directory(&computer.directory.path().join("vault")).unwrap();
    computer.put("entries.enc", fixture);
    computer
}

#[test]
fn spec_vaultshort_011_earlier_file_gains_a_code() {
    let computer = earlier(include_bytes!("fixtures/format-one.enc"));
    let session = computer.connect("window");
    let lease = session.lease();
    let name = EntryName::new("example-secret").unwrap();
    let read = || computer.vault.read(&name).unwrap().unwrap().to_vec();
    computer.open(&session, EARLIER).unwrap();
    assert_eq!(
        computer
            .vault
            .standing()
            .unwrap()
            .recovery_code_set_at_unix_ms,
        None
    );
    let code = computer.code(&session);
    assert_eq!(read(), b"public fixture value");
    computer.vault.write(&name, b"new value").unwrap();
    computer.vault.lock(&lease).unwrap();
    computer.open(&session, EARLIER).unwrap();
    assert_eq!(read(), b"new value");
    computer.vault.lock(&lease).unwrap();
    computer.vault.unlock_with_code(&lease, code).unwrap();
    assert_eq!(read(), b"new value");
}

#[test]
fn spec_vaultshort_011_earlier_file_opens() {
    let computer = earlier(include_bytes!("fixtures/format-one.enc"));
    let before = computer.bytes("entries.enc");
    let session = computer.connect("window");
    computer.open(&session, EARLIER).unwrap();
    let name = EntryName::new("example-secret").unwrap();
    assert_eq!(
        computer.vault.read(&name).unwrap().unwrap().as_slice(),
        b"public fixture value"
    );
    assert_eq!(computer.bytes("entries.enc"), before);
}

#[test]
fn spec_vaultshort_011_old_copy_stays_old() {
    let computer = earlier(include_bytes!("fixtures/format-one.enc"));
    let session = computer.connect("window");
    computer.open(&session, EARLIER).unwrap();
    let old_copy = computer.bytes("entries.enc");
    let code = computer.code(&session);
    let name = EntryName::new("example-secret").unwrap();
    computer.vault.write(&name, b"new value").unwrap();
    let old = earlier(&old_copy);
    let session = old.connect("old copy");
    assert_eq!(
        old.vault.unlock_with_code(&session.lease(), code),
        Err(Failure::WrongRecoveryCode)
    );
    old.open(&session, EARLIER).unwrap();
    assert_eq!(
        old.vault.read(&name).unwrap().unwrap().as_slice(),
        b"public fixture value"
    );
}

#[test]
fn spec_vaultshort_007_a_cleared_run_takes_nothing_back() {
    let (computer, session, _) = Computer::set_up(SHORT);
    computer.vault.lock(&session.lease()).unwrap();
    let process = || {
        EncryptedFileVault::new(computer.directory.path().join("vault"), Arc::new(OsEntropy))
            .with_recovery(computer.keys.clone(), Arc::new(Wall))
    };
    let (first, second) = (process(), process());
    let unjudged = first.change_tries(TriesChange::Add).unwrap();
    second.change_tries(TriesChange::Clear).unwrap();
    let wrong = second.change_tries(TriesChange::Add).unwrap();
    assert_eq!(
        first.change_tries(TriesChange::GiveBack(unjudged)),
        Ok(wrong)
    );
}

#[test]
fn spec_vaultshort_007_a_change_to_a_short_password_starts_a_count() {
    let (mut computer, session, _) = Computer::set_up(LONG);
    computer
        .vault
        .change_passphrase(&session.lease(), phrase(SHORT))
        .unwrap();
    drop(session);
    computer.restart();
    let session = computer.connect("window");
    assert_eq!(computer.vault.standing().unwrap().retry_after_seconds, 0);
    assert_eq!(computer.open(&session, SHORT), Ok(Status::Unlocked));
}

#[test]
fn spec_vaultshort_010_only_an_authenticated_public_half_is_answered() {
    let (computer, session, _) = Computer::set_up(LONG);
    let lease = session.lease();
    let opened = computer.vault.unlocked_generation().unwrap();
    let other = RecoveryKey::of(&RecoveryCode::from_random([5; 16].into()))
        .unwrap()
        .public_key;
    let genuine = computer.bytes("entries.enc");
    let replaced = |at: usize, half: &[u8; 32]| {
        let mut bytes = genuine.clone();
        bytes[at..at + 32].copy_from_slice(half);
        computer.put("entries.enc", &bytes);
    };
    replaced(149, &other.approver);
    assert_eq!(computer.vault.recovery(), Err(Failure::Unavailable));
    replaced(117, &other.sealing);
    assert_eq!(computer.vault.recovery(), Err(Failure::Unavailable));
    assert_eq!(
        computer.vault.use_persons_code(&lease, opened, other),
        Err(Failure::Unavailable)
    );
    computer.vault.lock(&lease).unwrap();
    let records = computer.records();
    assert_eq!(computer.vault.recovery(), Err(Failure::Locked));
    assert_eq!(
        computer.vault.use_persons_code(&lease, opened, other),
        Err(Failure::Locked)
    );
    assert_eq!(computer.records(), records);
}

#[test]
fn spec_vaultshort_005_a_stalled_key_store_holds_up_no_long_password() {
    let (computer, session, _) = Computer::set_up(LONG);
    computer.keys.feels(KeyStoreMood::Slow);
    let lease = session.lease();
    assert_eq!(computer.vault.lock(&lease), Ok(Status::Locked));
    assert_eq!(computer.vault.standing().unwrap().status, Status::Locked);
    assert_eq!(computer.open(&session, LONG), Ok(Status::Unlocked));
    assert_eq!(computer.vault.standing().unwrap().status, Status::Unlocked);
}

#[test]
fn spec_vaultshort_011_earlier_short_password_first() {
    let computer = earlier(include_bytes!("fixtures/legacy-weak.enc"));
    let session = computer.connect("window");
    computer.open(&session, "aaaaaaaaaaaa").unwrap();
    assert!(matches!(
        computer.vault.make_recovery_code(&session.lease()),
        Err(Failure::PasswordChangeNeeded)
    ));
    computer
        .vault
        .change_passphrase(&session.lease(), phrase(LONG))
        .unwrap();
    computer.open(&session, LONG).unwrap();
    computer.code(&session);
}

#[test]
fn spec_vaultshort_012_no_record_holds_a_code_or_password() {
    let (computer, session, code) = Computer::set_up(SHORT);
    computer.vault.lock(&session.lease()).unwrap();
    computer
        .vault
        .unlock_with_code(&session.lease(), code.clone())
        .unwrap();
    let records = computer.records();
    for group in code.written().split('-') {
        assert!(!records.contains(group));
    }
    assert!(!records.contains(SHORT));
    for action in [
        "recovery_code_made",
        "recovery_code_changed",
        "recovery_unlock",
    ] {
        assert!(records.contains(action), "{action}");
    }
    assert_eq!(code.written().len(), 34);
}

#[test]
fn spec_vaultshort_014_new_code_not_confirmed() {
    let (computer, session, old) = Computer::set_up(SHORT);
    let lease = session.lease();
    let made = computer.vault.make_recovery_code(&lease).unwrap();
    computer.publication.0.store(true, Ordering::SeqCst);
    assert_eq!(
        computer.vault.confirm_recovery_code(&lease, &made),
        Err(Failure::RecoveryCodeNotConfirmed)
    );
    computer.publication.0.store(false, Ordering::SeqCst);
    assert_eq!(computer.vault.status(), Ok(Status::Locked));
    assert_eq!(computer.open(&session, SHORT), Ok(Status::Unlocked));
    computer.holds_the_secret();
    computer.vault.lock(&lease).unwrap();
    assert_eq!(
        computer.vault.unlock_with_code(&lease, old),
        Err(Failure::WrongRecoveryCode)
    );
    computer.vault.unlock_with_code(&lease, made).unwrap();
}

type Then = Box<dyn FnOnce() -> Result<(), Failure> + Send>;
struct Meanwhile {
    file: FileAudit,
    then: std::sync::Mutex<Option<(&'static str, &'static str, Then)>>,
}
impl Audit for Meanwhile {
    fn record(&self, record: &AuditRecord) -> Result<(), Failure> {
        let then =
            self.then.lock().unwrap().take_if(|(action, result, _)| {
                (record.action, record.result) == (*action, *result)
            });
        match then {
            Some((_, _, then)) => then(),
            None => self.file.record(record),
        }
    }
}
fn beside(
    computer: &Computer,
    action: &'static str,
    result: &'static str,
    then: Then,
) -> Arc<Vault> {
    beside_with(computer, Arc::new(files_of(computer)), action, result, then)
}
fn files_of(computer: &Computer) -> EncryptedFileVault {
    EncryptedFileVault::new(computer.directory.path().join("vault"), Arc::new(OsEntropy))
        .with_recovery(computer.keys.clone(), Arc::new(Wall))
}
fn beside_with(
    computer: &Computer,
    files: Arc<dyn Repository>,
    action: &'static str,
    result: &'static str,
    then: Then,
) -> Arc<Vault> {
    let directory = computer.directory.path();
    Vault::new(
        files,
        Arc::new(Meanwhile {
            file: FileAudit::new(directory.join("audit-beside"), Arc::new(Wall)),
            then: std::sync::Mutex::new(Some((action, result, then))),
        }),
        computer.clock.clone(),
    )
}
fn caller() -> Caller {
    Caller {
        principal: "owner".into(),
        credential: "beside".into(),
    }
}

#[test]
fn spec_vaultshort_007_two_processes_owe_one_wait() {
    two_processes_owe_one_wait(30, |computer| Arc::new(files_of(computer)));
    two_processes_owe_one_wait(60, |computer| {
        Arc::new(Faulty {
            inner: files_of(computer),
            gives_back: false,
            unreadable: Default::default(),
        })
    });
}
fn two_processes_owe_one_wait(seconds: u64, files: impl Fn(&Computer) -> Arc<dyn Repository>) {
    let (computer, session, _) = Computer::set_up(SHORT);
    computer.vault.lock(&session.lease()).unwrap();
    for _ in 0..nessa_vault::contract::FAILED_ATTEMPTS - 1 {
        assert_eq!(
            computer.open(&session, OTHER_SHORT),
            Err(Failure::WrongPassphrase)
        );
    }
    let (first, lease) = (computer.vault.clone(), session.lease());
    let second = beside_with(
        &computer,
        files(&computer),
        "unlock",
        "requested",
        Box::new(move || {
            assert_eq!(
                first.unlock(&lease, phrase(OTHER_SHORT)),
                Err(Failure::WrongPassphrase)
            );
            Ok(())
        }),
    );
    let beside = second.session("beside".into(), caller());
    assert_eq!(
        second.unlock(&beside.lease(), phrase(SHORT)),
        Err(Failure::Busy)
    );
    assert_eq!(
        second.unlock(&beside.lease(), phrase(SHORT)),
        Err(Failure::Cooldown)
    );
    assert_eq!(second.standing().unwrap().retry_after_seconds, seconds);
}

#[test]
fn spec_vaultshort_014_a_code_change_without_a_record_locks_the_vault() {
    let (computer, session, _) = Computer::set_up(SHORT);
    computer.vault.lock(&session.lease()).unwrap();
    let vault = beside(
        &computer,
        "recovery_code_changed",
        "committed",
        Box::new(|| Err(Failure::AuditUnavailable)),
    );
    let window = vault.session("beside".into(), caller());
    let lease = window.lease();
    vault.unlock(&lease, phrase(SHORT)).unwrap();
    let made = vault.make_recovery_code(&lease).unwrap();
    assert_eq!(
        vault.confirm_recovery_code(&lease, &made),
        Err(Failure::RecoveryCodeNotConfirmed)
    );
    assert_eq!(vault.status(), Ok(Status::Locked));
    vault.unlock_with_code(&lease, made).unwrap();
}

#[test]
fn spec_vaultshort_014_a_code_change_lost_to_a_lock_is_recorded() {
    let (computer, session, code) = Computer::set_up(SHORT);
    computer.vault.lock(&session.lease()).unwrap();
    let window = Arc::new(std::sync::OnceLock::<(Arc<Vault>, Lease)>::new());
    let locked = window.clone();
    let vault = beside(
        &computer,
        "recovery_code_changed",
        "requested",
        Box::new(move || {
            let (vault, lease) = locked.get().unwrap();
            assert_eq!(vault.lock(lease), Ok(Status::Locked));
            Ok(())
        }),
    );
    let owner = vault.session("beside".into(), caller());
    let lease = owner.lease();
    assert!(window.set((vault.clone(), lease.clone())).is_ok());
    vault.unlock(&lease, phrase(SHORT)).unwrap();
    let made = vault.make_recovery_code(&lease).unwrap();
    assert_eq!(
        vault.confirm_recovery_code(&lease, &made),
        Err(Failure::Locked)
    );
    let journal = computer.directory.path().join("audit-beside/events.json");
    assert!(std::fs::read_to_string(journal)
        .unwrap()
        .contains("not_published"));
    vault.unlock_with_code(&lease, code).unwrap();
}

#[test]
fn spec_vaultshort_009_a_stalled_key_store_holds_up_no_recovery_code() {
    let (computer, session, code) = Computer::set_up(SHORT);
    let lease = session.lease();
    computer.vault.lock(&lease).unwrap();
    computer.keys.feels(KeyStoreMood::Slow);
    let (vault, asking) = (computer.vault.clone(), lease.clone());
    let stalled = std::thread::spawn(move || vault.unlock(&asking, phrase(SHORT)));
    computer.keys.wait_until_asked();
    assert_eq!(computer.open(&session, SHORT), Err(Failure::Busy));
    assert_eq!(computer.vault.standing().unwrap().status, Status::Locked);
    assert_eq!(
        computer.vault.unlock_with_code(&lease, code),
        Ok(Status::Unlocked)
    );
    computer.holds_the_secret();
    computer.keys.feels(KeyStoreMood::Working);
    assert_eq!(stalled.join().unwrap(), Err(Failure::Busy));
    assert_eq!(computer.vault.status(), Ok(Status::Unlocked));
}

#[test]
fn spec_vaultshort_009_another_connections_stalled_password_holds_up_no_lock() {
    let (computer, session, code) = Computer::set_up(SHORT);
    let (lease, other) = (session.lease(), computer.connect("phone"));
    computer.keys.feels(KeyStoreMood::Slow);
    assert_eq!(computer.open(&other, SHORT), Err(Failure::SessionOwned));
    computer.vault.lock(&lease).unwrap();
    let (vault, asking) = (computer.vault.clone(), other.lease());
    let stalled = std::thread::spawn(move || vault.unlock(&asking, phrase(SHORT)));
    computer.keys.wait_until_asked();
    assert_eq!(computer.vault.lock(&lease), Err(Failure::SessionOwned));
    computer.vault.unlock_with_code(&lease, code).unwrap();
    assert_eq!(computer.vault.lock(&lease), Ok(Status::Locked));
    computer.keys.feels(KeyStoreMood::Working);
    assert_eq!(stalled.join().unwrap(), Err(Failure::Busy));
    assert_eq!(computer.vault.status(), Ok(Status::Locked));
}

#[test]
fn spec_vaultshort_009_a_lock_ends_a_password_still_waiting_for_the_key_store() {
    let (computer, session, _) = Computer::set_up(SHORT);
    let lease = session.lease();
    computer.vault.lock(&lease).unwrap();
    computer.keys.feels(KeyStoreMood::Slow);
    let (vault, asking) = (computer.vault.clone(), lease.clone());
    let stalled = std::thread::spawn(move || vault.unlock(&asking, phrase(SHORT)));
    computer.keys.wait_until_asked();
    assert_eq!(computer.vault.lock(&lease), Ok(Status::Locked));
    computer.keys.feels(KeyStoreMood::Working);
    assert_eq!(stalled.join().unwrap(), Err(Failure::Busy));
    assert_eq!(computer.vault.status(), Ok(Status::Locked));
}

struct Faulty {
    inner: EncryptedFileVault,
    gives_back: bool,
    unreadable: Arc<AtomicBool>,
}
impl Repository for Faulty {
    nessa_vault::passes_on_locks!(inner);
    fn change_tries(&self, change: TriesChange) -> Result<Tries, Failure> {
        match change {
            TriesChange::GiveBack(_) if !self.gives_back => Err(Failure::Unavailable),
            _ => self.inner.change_tries(change),
        }
    }
    fn configured(&self) -> Result<bool, Failure> {
        self.inner.configured()
    }
    fn unlock(
        &self,
        passphrase: &Passphrase,
        device: Option<&DeviceKey>,
    ) -> Result<VaultKey, Failure> {
        if self.unreadable.load(Ordering::SeqCst) {
            return Err(Failure::Unavailable);
        }
        self.inner.unlock(passphrase, device)
    }
    fn change_passphrase(
        &self,
        key: &VaultKey,
        passphrase: &Passphrase,
        device: Option<&DeviceKey>,
    ) -> ChangePublication {
        self.inner.change_passphrase(key, passphrase, device)
    }
    fn read(&self, key: &VaultKey, name: &EntryName) -> Result<Option<Secret>, Failure> {
        self.inner.read(key, name)
    }
    fn write(&self, key: &VaultKey, name: &EntryName, value: &[u8]) -> Result<(), Failure> {
        self.inner.write(key, name, value)
    }
    fn delete(&self, key: &VaultKey, name: &EntryName) -> Result<(), Failure> {
        self.inner.delete(key, name)
    }
}

#[test]
fn spec_vaultshort_007_a_try_never_judged_costs_nothing_unless_it_stays_counted() {
    for (gives_back, seconds) in [(true, 0), (false, 30)] {
        let (computer, session, _) = Computer::set_up(SHORT);
        computer.vault.lock(&session.lease()).unwrap();
        wrong(&computer, &session, 4);
        let unreadable = Arc::new(AtomicBool::new(true));
        let files = Faulty {
            inner: files_of(&computer),
            gives_back,
            unreadable: unreadable.clone(),
        };
        let vault = beside_with(&computer, Arc::new(files), "", "", Box::new(|| Ok(())));
        let window = vault.session("beside".into(), caller());
        assert_eq!(
            vault.unlock(&window.lease(), phrase(SHORT)),
            Err(Failure::Unavailable)
        );
        assert_eq!(vault.standing().unwrap().retry_after_seconds, seconds);
        unreadable.store(false, Ordering::SeqCst);
        let again = vault.unlock(&window.lease(), phrase(SHORT));
        assert_eq!(again.is_ok(), gives_back, "{again:?}");
    }
}

struct NoEvidence(AtomicBool);
impl Audit for NoEvidence {
    fn record(&self, _: &AuditRecord) -> Result<(), Failure> {
        if self.0.load(Ordering::SeqCst) {
            Err(Failure::AuditUnavailable)
        } else {
            Ok(())
        }
    }
}
#[test]
fn spec_vaultshort_012_no_code_is_shown_without_a_record() {
    let directory = tempfile::tempdir().unwrap();
    let audit = Arc::new(NoEvidence(AtomicBool::new(true)));
    let vault = Vault::new(
        Arc::new(
            EncryptedFileVault::new(directory.path().join("vault"), Arc::new(OsEntropy))
                .with_recovery(Arc::new(StandInDeviceKeys::default()), Arc::new(Wall)),
        ),
        audit,
        Arc::new(Time(AtomicU64::new(0))),
    );
    let session = vault.session(
        "window".into(),
        Caller {
            principal: "owner".into(),
            credential: "window".into(),
        },
    );
    assert!(matches!(
        vault.make_recovery_code(&session.lease()),
        Err(Failure::AuditUnavailable)
    ));
}

struct NoEntropy;
impl Entropy for NoEntropy {
    fn fill(&self, _: &mut [u8]) -> Result<(), Failure> {
        Err(Failure::Unavailable)
    }
}
#[test]
fn spec_vaultshort_008_no_code_without_entropy() {
    let directory = tempfile::tempdir().unwrap();
    let repository = EncryptedFileVault::new(directory.path().join("vault"), Arc::new(NoEntropy));
    assert!(matches!(repository.make_code(), Err(Failure::Unavailable)));
}

#[test]
fn spec_vaultshort_007_many_processes_guessing_together_get_no_more_tries() {
    let (computer, mut session, _) = Computer::set_up(SHORT);
    session.close().unwrap();
    let judged = AtomicU64::new(0);
    let start = std::sync::Barrier::new(6);
    std::thread::scope(|scope| {
        for guesser in 0..6_u64 {
            let (computer, judged, start) = (&computer, &judged, &start);
            scope.spawn(move || {
                let open = || {
                    Computer::start(
                        computer.directory.path(),
                        &computer.keys,
                        &computer.publication,
                        &computer.clock,
                    )
                };
                let mut vault = open();
                for second in 0..45_u64 {
                    start.wait();
                    if guesser == 0 {
                        computer.clock.0.store(second * 10, Ordering::SeqCst);
                    }
                    start.wait();
                    if (second + guesser) % 11 == 0 {
                        vault = open();
                    }
                    let caller = Caller {
                        principal: "owner".into(),
                        credential: "guess".into(),
                    };
                    let session = vault.session(format!("guess-{guesser}-{second}"), caller);
                    let guess = vault.unlock(&session.lease(), phrase(OTHER_SHORT));
                    if guess == Err(Failure::WrongPassphrase) {
                        judged.fetch_add(1, Ordering::SeqCst);
                    }
                }
            });
        }
    });
    let judged = judged.load(Ordering::SeqCst);
    assert!(judged <= 9, "{judged} guesses in 450 seconds");
}
