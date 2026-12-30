use nessa_local_storage::PrivateTempFile;
use nessa_timer::OsEntropy;
use nessa_vault::{
    application::{Audit, AuditRecord, Caller, Clock, ObservationClock, Session, Vault},
    domain::{ChangePublication, EntryName, Failure, Passphrase, RecoveryCode, Secret},
    infrastructure::{EncryptedFileVault, FileAudit, FilePublication, NativeFilePublication},
    test_support::{KeyStoreMood, StandInDeviceKeys},
};
use std::{
    collections::BTreeSet,
    path::Path,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
};

const PASSWORDS: [&str; 4] = [
    "7391",
    "8046",
    "cobalt orchard seven lanterns",
    "nine quiet rivers under glass",
];

struct Dice(Mutex<u64>);
impl Dice {
    fn below(&self, most: u64) -> u64 {
        let mut held = self.0.lock().unwrap();
        *held ^= *held << 13;
        *held ^= *held >> 7;
        *held ^= *held << 17;
        (*held >> 11) % most
    }
}

struct Disk {
    dice: Arc<Dice>,
    fails_one_in: AtomicU64,
}
impl Disk {
    fn holds(&self) -> Result<(), Failure> {
        match self.fails_one_in.load(Ordering::SeqCst) {
            0 => Ok(()),
            most if self.dice.below(most) == 0 => Err(Failure::Unavailable),
            _ => Ok(()),
        }
    }
}
impl FilePublication for Disk {
    fn prepare(&self, directory: &Path, bytes: &[u8]) -> Result<PrivateTempFile, Failure> {
        self.holds()?;
        NativeFilePublication.prepare(directory, bytes)
    }
    fn replace(&self, temporary: PrivateTempFile, destination: &Path) -> Result<(), Failure> {
        self.holds()?;
        NativeFilePublication.replace(temporary, destination)?;
        self.holds()
    }
    fn publish_new(&self, temporary: PrivateTempFile, destination: &Path) -> Result<(), Failure> {
        self.holds()?;
        NativeFilePublication.publish_new(temporary, destination)?;
        self.holds()
    }
    fn sync(&self, directory: &Path) -> Result<(), Failure> {
        self.holds()?;
        NativeFilePublication.sync(directory)
    }
}

struct Records {
    disk: Arc<Disk>,
    kept: FileAudit,
}
impl Audit for Records {
    fn record(&self, record: &AuditRecord) -> Result<(), Failure> {
        self.disk.holds().map_err(|_| Failure::AuditUnavailable)?;
        self.kept.record(record)
    }
}

struct Still;
impl Clock for Still {
    fn seconds(&self) -> u64 {
        0
    }
}
impl ObservationClock for Still {
    fn unix_millis(&self) -> Result<u64, Failure> {
        Ok(1_790_000_000_000)
    }
}

struct Owner {
    directory: tempfile::TempDir,
    disk: Arc<Disk>,
    keys: Arc<StandInDeviceKeys>,
    vault: Arc<Vault>,
    session: Session,
    passwords: BTreeSet<&'static str>,
    codes: BTreeSet<String>,
    values: BTreeSet<Vec<u8>>,
}

fn started(
    directory: &Path,
    disk: &Arc<Disk>,
    keys: &Arc<StandInDeviceKeys>,
) -> (Arc<Vault>, Session) {
    let files = EncryptedFileVault::with_publication(
        directory.join("vault"),
        Arc::new(OsEntropy),
        disk.clone(),
    )
    .with_recovery(keys.clone(), Arc::new(Still));
    let records = Records {
        disk: disk.clone(),
        kept: FileAudit::new(directory.join("audit"), Arc::new(Still)),
    };
    let vault = Vault::new(Arc::new(files), Arc::new(records), Arc::new(Still));
    let caller = Caller {
        principal: "owner".into(),
        credential: "window".into(),
    };
    static CONNECTIONS: AtomicU64 = AtomicU64::new(0);
    let connection = CONNECTIONS.fetch_add(1, Ordering::SeqCst);
    let session = vault.session(format!("window-{connection}"), caller);
    (vault, session)
}

fn phrase(text: &str) -> Passphrase {
    Passphrase::new(text.into()).unwrap()
}

fn entry() -> EntryName {
    EntryName::new("kept").unwrap()
}

impl Owner {
    fn set_up(dice: &Arc<Dice>) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let disk = Arc::new(Disk {
            dice: dice.clone(),
            fails_one_in: AtomicU64::new(0),
        });
        let keys = Arc::new(StandInDeviceKeys::default());
        let (vault, session) = started(directory.path(), &disk, &keys);
        let lease = session.lease();
        let code = vault.make_recovery_code(&lease).unwrap().written();
        vault
            .confirm_recovery_code(&lease, &RecoveryCode::read(&code).unwrap())
            .unwrap();
        let first = PASSWORDS[dice.below(4) as usize];
        let kept = [(entry(), Secret::new(vec![0]))];
        vault.create(&lease, phrase(first), &kept).unwrap();
        Self {
            directory,
            disk,
            keys,
            vault,
            session,
            passwords: [first].into(),
            codes: [code.to_string()].into(),
            values: [vec![0]].into(),
        }
    }

    fn changes_the_password(&mut self, to: &'static str) {
        let changed = self
            .vault
            .change_passphrase(&self.session.lease(), phrase(to));
        match changed.map(|receipt| receipt.publication()) {
            Ok(ChangePublication::Committed) => self.passwords = [to].into(),
            Ok(ChangePublication::Uncertain(_)) => {
                self.passwords.insert(to);
            }
            Ok(ChangePublication::Unchanged(_)) | Err(_) => {}
        }
    }

    fn changes_the_code(&mut self) {
        let lease = self.session.lease();
        let Ok(made) = self.vault.make_recovery_code(&lease) else {
            return;
        };
        let written = made.written().to_string();
        let typed = RecoveryCode::read(&written).unwrap();
        match self.vault.confirm_recovery_code(&lease, &typed) {
            Ok(_) => self.codes = [written].into(),
            Err(Failure::RecoveryCodeNotConfirmed) => {
                self.codes.insert(written);
            }
            Err(_) => {}
        }
    }

    fn writes(&mut self, value: Vec<u8>) {
        match self.vault.write(&entry(), &value) {
            Ok(()) => self.values = [value].into(),
            Err(_) => {
                self.values.insert(value);
            }
        }
    }

    fn restarts(&mut self) {
        let (vault, session) = started(self.directory.path(), &self.disk, &self.keys);
        (self.vault, self.session) = (vault, session);
    }

    fn opens_again(&mut self, said: &str) {
        self.disk.fails_one_in.store(0, Ordering::SeqCst);
        self.keys.feels(KeyStoreMood::Working);
        self.restarts();
        let fits = |owner: &Self, code: &str| {
            let typed = RecoveryCode::read(code).unwrap();
            let lease = owner.session.lease();
            let opened = owner.vault.unlock_with_code(&lease, typed).is_ok();
            if opened {
                owner.vault.lock(&lease).unwrap();
            }
            opened
        };
        let codes: Vec<_> = self.codes.iter().filter(|one| fits(self, one)).collect();
        assert_eq!(codes.len(), 1, "{said}: one code opens the vault");
        let codes = [codes[0].clone()].into();
        let open = self.passwords.iter().copied().find(|password| {
            let lease = self.session.lease();
            self.vault.unlock(&lease, phrase(password)).is_ok()
        });
        let password = open.unwrap_or_else(|| panic!("{said}: no password opens the vault"));
        let value = self.vault.read(&entry()).unwrap().unwrap().to_vec();
        assert!(
            self.values.contains(&value),
            "{said}: what was kept is there"
        );
        self.codes = codes;
        self.passwords = [password].into();
        self.values = [value].into();
    }
}

#[test]
fn spec_vaultshort_015_an_owner_always_gets_back_in() {
    let number = |name: &str, otherwise: u64| {
        std::env::var(name).map_or(otherwise, |text| text.parse().unwrap())
    };
    let from = number("NESSA_RUN_FROM", 1);
    for seed in from..from + number("NESSA_RUNS", 2) {
        let dice = Arc::new(Dice(Mutex::new(
            seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1,
        )));
        let mut owner = Owner::set_up(&dice);
        let mut said = format!("seed {seed}");
        for step in 0..12_u8 {
            owner
                .disk
                .fails_one_in
                .store([0, 3, 6, 12][dice.below(4) as usize], Ordering::SeqCst);
            if dice.below(6) == 0 {
                owner.keys.feels(KeyStoreMood::Refuses);
            }
            match dice.below(4) {
                0 | 1 => {
                    let to = PASSWORDS[dice.below(4) as usize];
                    said += &format!(", password {to}");
                    owner.changes_the_password(to);
                }
                2 => {
                    said += ", code";
                    owner.changes_the_code();
                }
                _ => {
                    said += ", write";
                    owner.writes(vec![step + 1]);
                }
            }
            if dice.below(3) > 0 {
                said += ", restart";
                owner.opens_again(&said);
            }
        }
        owner.opens_again(&said);
    }
}
