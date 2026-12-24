use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use nessa_contract_machines::methods::{
    VaultChangePassphrase, VaultConfirmRecoveryCode, VaultLock, VaultMakeRecoveryCode, VaultSetup,
    VaultStatus, VaultUnlock, VaultUnlockWithRecoveryCode,
};
use nessa_gateway_frame::testing::StandInConnection;
use nessa_gateway_frame::testing::{ask, owner, owner_on, person, Happened, Said};
use nessa_gateway_frame::{Caller, ConnectionIds, OnConnection, UntilItEnds};
use nessa_gateway_machines::local_vault::{
    KeptVault, Migration, MigrationSnapshot, OnVaultOpened, VaultArea,
};
use nessa_vault::application::{
    Audit, AuditRecord, Clock, Lease, ObservationClock, Repository, Vault,
};
use nessa_vault::contract::{COOLDOWN_SECONDS, FAILED_ATTEMPTS};
use nessa_vault::domain::{
    ChangePublication, DeviceKey, EntryName, Failure, Passphrase, Secret, Status, VaultKey,
};
use nessa_vault::infrastructure::{EncryptedFileVault, OsEntropy};
use nessa_vault::test_support::{KeyStoreMood, StandInDeviceKeys};
use serde_json::{json, Value};

const LONG: &str = "long disposable test passphrase";
const OTHER: &str = "another disposable test passphrase";
const NOW_MS: u64 = 1_793_030_400_000;

struct Time;

impl Clock for Time {
    fn seconds(&self) -> u64 {
        0
    }
}

impl ObservationClock for Time {
    fn unix_millis(&self) -> Result<u64, Failure> {
        Ok(NOW_MS)
    }
}

#[derive(Clone, Default)]
struct Records {
    kept: Arc<Mutex<Vec<[String; 5]>>>,
    refuses: Arc<Mutex<Option<(&'static str, &'static str)>>>,
}

impl Records {
    fn refuse(&self, action: &'static str, result: &'static str) {
        *self.refuses.lock().unwrap() = Some((action, result));
    }

    fn last(&self) -> [String; 5] {
        self.kept.lock().unwrap().last().unwrap().clone()
    }
}

impl Audit for Records {
    fn record(&self, record: &AuditRecord) -> Result<(), Failure> {
        if *self.refuses.lock().unwrap() == Some((record.action, record.result)) {
            return Err(Failure::AuditUnavailable);
        }
        self.kept.lock().unwrap().push([
            record.caller.principal.clone(),
            record.caller.credential.clone(),
            record.action.to_owned(),
            record.cause.to_owned(),
            record.result.to_owned(),
        ]);
        Ok(())
    }
}

#[derive(Default)]
struct OldSecrets {
    unreadable: AtomicBool,
    unfinished: AtomicBool,
}

struct Found(Vec<EntryName>);

impl Migration for OldSecrets {
    fn capture(&self) -> Result<Box<dyn MigrationSnapshot>, Failure> {
        if self.unreadable.load(Ordering::SeqCst) {
            return Err(Failure::MigrationUnavailable);
        }
        let missing = self.unfinished.load(Ordering::SeqCst);
        let never_moved = EntryName::new("never-moved").unwrap();
        Ok(Box::new(Found(
            missing.then_some(never_moved).into_iter().collect(),
        )))
    }
}

impl MigrationSnapshot for Found {
    fn entries(&self) -> &[(EntryName, Secret)] {
        &[]
    }

    fn required(&self) -> &[EntryName] {
        &self.0
    }

    fn retire(&self) -> Result<(), Failure> {
        Ok(())
    }
}

#[derive(Default)]
struct Told(Mutex<Vec<Lease>>);

impl OnVaultOpened for Told {
    fn opened(&self, lease: Lease) {
        self.0.lock().unwrap().push(lease);
    }
}

struct World {
    vault: Arc<Vault>,
    records: Records,
    old: Arc<OldSecrets>,
    told: Arc<Told>,
    area: Arc<VaultArea>,
    ids: ConnectionIds,
}

struct Window<'a> {
    world: &'a World,
    caller: Caller,
    ends: UntilItEnds,
}

impl World {
    fn of(repository: Arc<dyn Repository>) -> Self {
        let records = Records::default();
        let vault = Vault::new(repository, Arc::new(records.clone()), Arc::new(Time));
        let (old, told) = (Arc::new(OldSecrets::default()), Arc::new(Told::default()));
        let kept = KeptVault {
            vault: vault.clone(),
            migration: old.clone(),
        };
        Self {
            area: VaultArea::new(Some(kept), None, Some(told.clone())),
            vault,
            records,
            old,
            told,
            ids: ConnectionIds::default(),
        }
    }

    fn at(root: &Path) -> Self {
        Self::of(Arc::new(EncryptedFileVault::new(
            root.join("vault"),
            Arc::new(OsEntropy),
        )))
    }

    fn with_key_store(root: &Path, keys: &Arc<StandInDeviceKeys>) -> Self {
        let files = EncryptedFileVault::new(root.join("vault"), Arc::new(OsEntropy));
        Self::of(Arc::new(files.with_recovery(keys.clone(), Arc::new(Time))))
    }

    fn window(&self) -> Window<'_> {
        let connection = StandInConnection::with_room_for(1, &self.ids);
        Window {
            world: self,
            ends: self.area.opened(connection.opened("ada", "acme")),
            caller: owner_on(&connection, person("ada", "acme")),
        }
    }
}

macro_rules! asks {
    ($($name:ident $method:ident)*) => {
        impl Window<'_> {
            $(async fn $name(&self, params: Value) -> Result<Value, Said> {
                ask::<$method>(&*self.world.area, &self.caller, params).await
            })*
        }
    };
}

asks! {
    status VaultStatus
    setup VaultSetup
    unlock VaultUnlock
    change VaultChangePassphrase
    make_code VaultMakeRecoveryCode
    confirm_code VaultConfirmRecoveryCode
    unlock_with_code VaultUnlockWithRecoveryCode
    lock VaultLock
}

fn typed(passphrase: &str) -> Value {
    json!({ "passphrase": passphrase })
}

fn none() -> Value {
    json!({})
}

fn state(answer: Result<Value, Said>) -> Value {
    answer.expect("the vault answers")["state"].clone()
}

fn nothing(code: &'static str) -> Result<Value, Said> {
    Err((Happened::Nothing, code, None))
}

fn unknown(code: &'static str) -> Result<Value, Said> {
    Err((Happened::Unknown, code, None))
}

#[tokio::test]
async fn only_the_window_that_opened_it_changes_the_passphrase_and_a_change_locks_it() {
    let root = tempfile::tempdir().unwrap();
    let world = World::at(root.path());
    let (window, other) = (world.window(), world.window());
    assert_eq!(state(window.setup(typed(LONG)).await), "unlocked");
    let name = EntryName::new("synthetic-credential").unwrap();
    world.vault.write(&name, b"synthetic value").unwrap();
    let file = root.path().join("vault/entries.enc");
    let bytes = std::fs::read(&file).unwrap();

    assert_eq!(
        other.change(typed(OTHER)).await,
        nothing("vault_session_owned")
    );
    assert_eq!(
        window.change(typed("aaaaaaaaaaaaaaa")).await,
        nothing("vault_passphrase_policy")
    );
    assert_eq!(world.vault.status(), Ok(Status::Unlocked));
    assert_eq!(std::fs::read(&file).unwrap(), bytes);

    assert_eq!(
        window.change(typed(OTHER)).await,
        Ok(json!({ "state": "locked" }))
    );
    assert!(world.vault.read(&name).is_err());
    assert_eq!(window.change(typed(LONG)).await, nothing("vault_locked"));
    assert_eq!(
        window.unlock(typed(LONG)).await,
        nothing("vault_wrong_passphrase")
    );
    assert_eq!(state(window.unlock(typed(OTHER)).await), "unlocked");
    let kept = world.vault.read(&name).unwrap().unwrap();
    assert_eq!(kept.as_slice(), b"synthetic value");
}

#[tokio::test]
async fn a_window_that_goes_locks_only_the_vault_it_opened() {
    let root = tempfile::tempdir().unwrap();
    let world = World::at(root.path());
    let (window, other) = (world.window(), world.window());
    assert_eq!(state(window.setup(typed(LONG)).await), "unlocked");
    assert_eq!(
        other.unlock(typed(LONG)).await,
        nothing("vault_session_owned")
    );
    assert_eq!(other.lock(none()).await, nothing("vault_session_owned"));

    drop(other.ends);
    assert_eq!(world.vault.status(), Ok(Status::Unlocked));

    let Window { caller, ends, .. } = window;
    drop(ends);
    assert_eq!(world.vault.status(), Ok(Status::Locked));
    assert_eq!(
        world.records.last(),
        [
            "ada",
            "credential",
            "lock",
            "connection_closed",
            "key_cleared"
        ]
    );
    assert_eq!(
        ask::<VaultUnlock>(&*world.area, &caller, typed(LONG)).await,
        nothing("vault_session_closed")
    );
    assert_eq!(world.vault.status(), Ok(Status::Locked));
}

#[tokio::test]
async fn spec_vaultshort_012_wire_lifecycle() {
    let root = tempfile::tempdir().unwrap();
    let keys = Arc::new(StandInDeviceKeys::default());
    let world = World::with_key_store(root.path(), &keys);
    let window = world.window();
    let four = || typed("7391");
    assert_eq!(
        window.status(none()).await,
        Ok(json!({ "state": "unconfigured", "shortPassword": true, "retryAfterSeconds": 0 }))
    );
    assert_eq!(
        window.setup(four()).await,
        nothing("vault_recovery_code_needed")
    );
    let made = window.make_code(none()).await.unwrap();
    let code = made["code"].as_str().unwrap().to_owned();
    assert_eq!(
        window.confirm_code(json!({ "code": "typo" })).await,
        nothing("vault_recovery_code_invalid")
    );
    let small = json!({ "code": code.to_lowercase() });
    assert_eq!(state(window.confirm_code(small).await), "unconfigured");
    let open = json!({
        "state": "unlocked", "shortPassword": true, "retryAfterSeconds": 0,
        "recoveryCodeSetAt": NOW_MS
    });
    assert_eq!(window.setup(four()).await, Ok(open.clone()));
    drop(window);

    let restarted = World::with_key_store(root.path(), &keys);
    let window = restarted.window();
    assert_eq!(window.unlock(four()).await, Ok(open.clone()));
    drop(window);

    keys.wipe();
    let window = restarted.window();
    assert_eq!(
        window.unlock(four()).await,
        nothing("vault_device_key_missing")
    );
    assert_eq!(
        window.unlock_with_code(json!({ "code": code })).await,
        Ok(open)
    );
    assert_eq!(
        window.make_code(none()).await,
        nothing("vault_password_change_needed")
    );
    let kept = every_file(root.path());
    assert!(!kept.is_empty());
    for (path, bytes) in kept {
        let text = String::from_utf8_lossy(&bytes).to_uppercase();
        assert!(!text.contains(&code), "{path:?} holds the code");
    }
}

fn every_file(folder: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let entries = std::fs::read_dir(folder).unwrap();
    let paths = entries.map(|entry| entry.unwrap().path());
    let files = paths.map(|path| match path.is_dir() {
        true => every_file(&path),
        false => vec![(path.clone(), std::fs::read(&path).unwrap())],
    });
    files.flatten().collect()
}

#[tokio::test]
async fn spec_vaultshort_009_an_unfinished_import_does_not_hold_up_the_recovery_code() {
    let root = tempfile::tempdir().unwrap();
    let keys = Arc::new(StandInDeviceKeys::default());
    let world = World::with_key_store(root.path(), &keys);
    let window = world.window();
    let code = window.make_code(none()).await.unwrap();
    window.confirm_code(code.clone()).await.unwrap();
    assert_eq!(state(window.setup(typed("7391")).await), "unlocked");
    window.lock(none()).await.unwrap();

    world.old.unreadable.store(true, Ordering::SeqCst);
    assert_eq!(
        window.unlock(typed("7391")).await,
        nothing("vault_migration_unavailable")
    );
    assert_eq!(state(window.unlock_with_code(code).await), "unlocked");
}

#[tokio::test]
async fn a_vault_whose_old_secrets_were_not_all_moved_is_locked_again_and_nobody_is_told() {
    let root = tempfile::tempdir().unwrap();
    let world = World::at(root.path());
    let window = world.window();
    world.old.unfinished.store(true, Ordering::SeqCst);
    assert_eq!(
        window.setup(typed(LONG)).await,
        nothing("vault_migration_unavailable")
    );
    assert_eq!(world.vault.status(), Ok(Status::Unconfigured));

    world.old.unfinished.store(false, Ordering::SeqCst);
    window.setup(typed(LONG)).await.unwrap();
    window.lock(none()).await.unwrap();
    assert_eq!(world.told.0.lock().unwrap().len(), 1);

    world.old.unfinished.store(true, Ordering::SeqCst);
    assert_eq!(
        window.unlock(typed(LONG)).await,
        unknown("vault_migration_unavailable")
    );
    assert_eq!(world.vault.status(), Ok(Status::Locked));
    assert_eq!(world.told.0.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn whoever_waits_for_the_vault_is_handed_the_lease_that_opened_it() {
    let root = tempfile::tempdir().unwrap();
    let world = World::at(root.path());
    let (window, other) = (world.window(), world.window());
    window.setup(typed(LONG)).await.unwrap();
    window.status(none()).await.unwrap();
    window.lock(none()).await.unwrap();
    assert!(window.unlock(typed(OTHER)).await.is_err());
    assert_eq!(world.told.0.lock().unwrap().len(), 1);

    other.unlock(typed(LONG)).await.unwrap();
    let told = world.told.0.lock().unwrap();
    assert_eq!(told.len(), 2);
    assert!(!world.vault.is_open_for(&told[0]));
    assert!(world.vault.is_open_for(&told[1]));
}

#[tokio::test]
async fn a_stalled_key_store_offers_no_short_password_and_holds_up_nothing() {
    let root = tempfile::tempdir().unwrap();
    let keys = Arc::new(StandInDeviceKeys::default());
    let world = World::with_key_store(root.path(), &keys);
    let window = world.window();
    keys.feels(KeyStoreMood::Slow);
    for (answer, state) in [
        (window.setup(typed(LONG)).await, "unlocked"),
        (window.lock(none()).await, "locked"),
        (window.unlock(typed(LONG)).await, "unlocked"),
    ] {
        let answer = answer.unwrap();
        assert_eq!(answer["state"], state);
        assert_eq!(answer["shortPassword"], false);
    }
    keys.feels(KeyStoreMood::Working);
    let again = window.status(none()).await.unwrap();
    assert_eq!(again["shortPassword"], true);
}

#[tokio::test]
async fn a_wrong_run_of_passwords_tells_every_window_how_long_to_wait() {
    let root = tempfile::tempdir().unwrap();
    let world = World::at(root.path());
    let window = world.window();
    window.setup(typed(LONG)).await.unwrap();
    window.lock(none()).await.unwrap();
    for _ in 0..FAILED_ATTEMPTS {
        assert_eq!(
            window.unlock(typed("wrong")).await,
            nothing("vault_wrong_passphrase")
        );
    }
    let other = world.window();
    assert_eq!(other.unlock(typed(LONG)).await, nothing("vault_cooldown"));
    assert_eq!(
        other.status(none()).await,
        Ok(json!({
            "state": "locked", "shortPassword": false, "retryAfterSeconds": COOLDOWN_SECONDS
        }))
    );
}

#[tokio::test]
async fn a_record_that_is_not_kept_says_the_vault_may_have_moved() {
    let root = tempfile::tempdir().unwrap();
    let world = World::at(root.path());
    let window = world.window();
    world.records.refuse("setup", "published");
    assert_eq!(
        window.setup(typed(LONG)).await,
        unknown("vault_audit_unavailable")
    );
    assert_eq!(world.vault.status(), Ok(Status::Locked));

    assert_eq!(state(window.unlock(typed(LONG)).await), "unlocked");
    world.records.refuse("lock", "key_cleared");
    assert_eq!(
        window.lock(none()).await,
        unknown("vault_audit_unavailable")
    );
    assert_eq!(world.vault.status(), Ok(Status::Locked));

    world.records.refuse("recovery_code_made", "not_in_use");
    window.unlock(typed(LONG)).await.unwrap();
    assert_eq!(
        window.make_code(none()).await,
        nothing("vault_audit_unavailable")
    );
}

struct EndsAs {
    files: EncryptedFileVault,
    publication: Option<ChangePublication>,
}

impl Repository for EndsAs {
    nessa_vault::passes_on_recovery!(files);

    fn configured(&self) -> Result<bool, Failure> {
        self.files.configured()
    }

    fn unlock(
        &self,
        passphrase: &Passphrase,
        device: Option<&DeviceKey>,
    ) -> Result<VaultKey, Failure> {
        self.files.unlock(passphrase, device)
    }

    fn read(&self, key: &VaultKey, name: &EntryName) -> Result<Option<Secret>, Failure> {
        self.files.read(key, name)
    }

    fn write(&self, key: &VaultKey, name: &EntryName, value: &[u8]) -> Result<(), Failure> {
        self.files.write(key, name, value)
    }

    fn delete(&self, key: &VaultKey, name: &EntryName) -> Result<(), Failure> {
        self.files.delete(key, name)
    }

    fn change_passphrase(
        &self,
        _: &VaultKey,
        _: &Passphrase,
        _: Option<&DeviceKey>,
    ) -> ChangePublication {
        self.publication.expect("the files break")
    }
}

#[tokio::test]
async fn a_change_tells_what_became_of_the_file_apart_from_what_was_recorded() {
    let unchanged = Some(ChangePublication::Unchanged(Failure::Unavailable));
    let uncertain = Some(ChangePublication::Uncertain(Failure::Unavailable));
    let committed = Some(ChangePublication::Committed);
    for (publication, refuses, expected) in [
        (committed, None, Ok(json!({ "state": "locked" }))),
        (
            committed,
            Some("committed"),
            unknown("vault_changed_audit_unavailable"),
        ),
        (unchanged, None, unknown("vault_change_unchanged")),
        (
            unchanged,
            Some("unchanged"),
            unknown("vault_change_unchanged_audit_unavailable"),
        ),
        (uncertain, None, unknown("vault_change_not_confirmed")),
        (
            uncertain,
            Some("not_confirmed"),
            unknown("vault_change_not_confirmed_audit_unavailable"),
        ),
        (None, None, unknown("vault_change_not_confirmed")),
    ] {
        let root = tempfile::tempdir().unwrap();
        let world = World::of(Arc::new(EndsAs {
            files: EncryptedFileVault::new(root.path().join("vault"), Arc::new(OsEntropy)),
            publication,
        }));
        let window = world.window();
        window.setup(typed(LONG)).await.unwrap();
        if let Some(result) = refuses {
            world.records.refuse("passphrase_change", result);
        }
        assert_eq!(
            window.change(typed(OTHER)).await,
            expected,
            "{publication:?} {refuses:?}"
        );
        assert_eq!(world.vault.status(), Ok(Status::Locked));
    }
}

#[tokio::test]
async fn a_gateway_without_a_vault_says_so() {
    let area = VaultArea::new(None, None, None);
    let caller = owner(person("ada", "acme"));
    assert_eq!(
        ask::<VaultStatus>(&*area, &caller, none()).await,
        nothing("vault_unavailable")
    );
    assert_eq!(
        ask::<VaultSetup>(&*area, &caller, typed(LONG)).await,
        nothing("vault_unavailable")
    );
}
