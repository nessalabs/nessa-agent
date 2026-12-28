use std::{path::PathBuf, sync::Arc};

use nessa_data::{BlockingDatabase, PoolOptions, PostgresTarget, SqlReader, SqlStore};
use nessa_deployment_core::Epoch;
use nessa_secrets::{
    application::{
        contract_tests::{
            key_wrap_contract, rotating_signer_contract, secret_store_contract,
            signer_race_contract, writer_race_contract, StoreHarness,
        },
        DataKey, DeploymentSigner, KeyWrap, KeyWraps, SealedReads, SealedRows, SecretError,
        SecretReader, SecretStore, SignerError, WrapContext, WrapError,
    },
    infrastructure::{
        FileKeyWrap, MemoryKeyWrap, MemorySealedRows, SqlSealedReads, SqlSealedRows, SCHEMA,
    },
    ScopeClass, SecretBody, SecretRef, SecretRevision, SecretScope,
};

fn memory_wraps() -> KeyWraps {
    KeyWraps::new(
        "org-1",
        Arc::new(MemoryKeyWrap::generate(ScopeClass::Org).unwrap()),
        "cell-1",
        Arc::new(MemoryKeyWrap::generate(ScopeClass::Cell).unwrap()),
    )
    .unwrap()
}

struct Memory {
    rows: MemorySealedRows,
    wraps: KeyWraps,
}

impl StoreHarness for Memory {
    fn open(&self, epoch: Epoch) -> (SecretStore, Arc<dyn SealedRows>) {
        self.rows.raise(epoch);
        let rows: Arc<dyn SealedRows> = Arc::new(self.rows.clone());
        (
            SecretStore::new(Arc::clone(&rows), self.wraps.clone()),
            rows,
        )
    }

    fn reader(&self) -> SecretReader {
        SecretReader::new(Arc::new(self.rows.clone()), self.wraps.clone())
    }
}

struct Sqlite {
    path: PathBuf,
    keys: PathBuf,
}

impl Sqlite {
    fn wraps(&self) -> KeyWraps {
        KeyWraps::new(
            "org-1",
            Arc::new(FileKeyWrap::open(&self.keys, ScopeClass::Org).unwrap()),
            "cell-1",
            Arc::new(FileKeyWrap::open(&self.keys, ScopeClass::Cell).unwrap()),
        )
        .unwrap()
    }
}

impl StoreHarness for Sqlite {
    fn open(&self, epoch: Epoch) -> (SecretStore, Arc<dyn SealedRows>) {
        let store = SqlStore::sqlite(&self.path, SCHEMA, epoch).unwrap();
        let rows: Arc<dyn SealedRows> = Arc::new(SqlSealedRows::new(store));
        (SecretStore::new(Arc::clone(&rows), self.wraps()), rows)
    }

    fn reader(&self) -> SecretReader {
        let reader = SqlReader::sqlite(&self.path, SCHEMA).unwrap();
        SecretReader::new(Arc::new(SqlSealedReads::new(reader)), self.wraps())
    }
}

fn private(directory: &tempfile::TempDir) -> PathBuf {
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    private
}

fn sqlite(directory: &tempfile::TempDir) -> Sqlite {
    let private = private(directory);
    Sqlite {
        path: private.join("secrets.sqlite3"),
        keys: private.join("keys"),
    }
}

#[test]
fn spec_dsec_002_key_wraps_memory() {
    key_wrap_contract(
        Arc::new(MemoryKeyWrap::generate(ScopeClass::Org).unwrap()),
        Arc::new(MemoryKeyWrap::generate(ScopeClass::Cell).unwrap()),
    );
}

#[test]
fn spec_dsec_002_key_wraps_file() {
    let directory = tempfile::tempdir().unwrap();
    let keys = private(&directory);
    key_wrap_contract(
        Arc::new(FileKeyWrap::open(&keys, ScopeClass::Org).unwrap()),
        Arc::new(FileKeyWrap::open(&keys, ScopeClass::Cell).unwrap()),
    );
}

#[test]
fn spec_dsec_005_a_key_file_is_made_once() {
    let directory = tempfile::tempdir().unwrap();
    let keys = private(&directory);
    let at = SecretRef::new(SecretScope::Org, "model-key:team:anthropic").unwrap();
    let context = WrapContext::new("org-1", &at);
    let key = DataKey::generate().unwrap();
    let first = FileKeyWrap::open(&keys, ScopeClass::Org).unwrap();
    let wrapped = first.wrap(&context, &key).unwrap();
    let second = FileKeyWrap::open(&keys, ScopeClass::Org).unwrap();
    assert_eq!(
        second.unwrap(&context, &wrapped).unwrap().expose(),
        key.expose()
    );
    let elsewhere = private(&tempfile::tempdir().unwrap());
    let other = FileKeyWrap::open(&elsewhere, ScopeClass::Org).unwrap();
    assert!(other.unwrap(&context, &wrapped).is_err());
}

#[test]
fn spec_dsec_005_racing_opens_share_one_key() {
    let directory = tempfile::tempdir().unwrap();
    let keys = private(&directory);
    let at = SecretRef::new(SecretScope::Cell, "sandbox-root-ca").unwrap();
    let context = WrapContext::new("cell-1", &at);
    let key = DataKey::generate().unwrap();
    let opened: Vec<FileKeyWrap> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..8)
            .map(|_| scope.spawn(|| FileKeyWrap::open(&keys, ScopeClass::Cell).unwrap()))
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect()
    });
    for wrap in &opened {
        let wrapped = wrap.wrap(&context, &key).unwrap();
        for other in &opened {
            assert_eq!(
                other.unwrap(&context, &wrapped).unwrap().expose(),
                key.expose()
            );
        }
    }
    let left: Vec<_> = std::fs::read_dir(&keys)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(left, ["cell.key"], "no draft of a losing key is left");
}

struct LooseWrap(ScopeClass);

impl KeyWrap for LooseWrap {
    fn class(&self) -> ScopeClass {
        self.0
    }

    fn wrap(&self, _: &WrapContext<'_>, key: &DataKey) -> Result<Vec<u8>, WrapError> {
        Ok(key.expose().to_vec())
    }

    fn unwrap(&self, _: &WrapContext<'_>, wrapped: &[u8]) -> Result<DataKey, WrapError> {
        DataKey::from_bytes(wrapped)
    }
}

#[test]
fn spec_dsec_002_a_moved_row_does_not_open() {
    let loose = |organization: &str| {
        KeyWraps::new(
            organization,
            Arc::new(LooseWrap(ScopeClass::Org)),
            "cell-1",
            Arc::new(LooseWrap(ScopeClass::Cell)),
        )
        .unwrap()
    };
    let rows = MemorySealedRows::new();
    let epoch = Epoch::new(1).unwrap();
    rows.raise(epoch);
    let store = SecretStore::new(Arc::new(rows.clone()), loose("org-1"));
    let home = SecretRef::new(SecretScope::Org, "connector:c1").unwrap();
    store
        .apply(
            epoch,
            &home,
            SecretRevision::ABSENT,
            &SecretBody::new(b"token"),
        )
        .unwrap();
    let (_, sealed) = rows.load(&home).unwrap().unwrap();
    for moved in [
        SecretRef::new(SecretScope::Org, "connector:c2").unwrap(),
        SecretRef::new(SecretScope::Person, "connector:c1").unwrap(),
        SecretRef::new(SecretScope::Cell, "connector:c1").unwrap(),
    ] {
        rows.apply(epoch, &moved, SecretRevision::ABSENT, Some(&sealed))
            .unwrap();
        assert!(
            matches!(store.load(&moved), Err(SecretError::Wrap(_))),
            "{moved}"
        );
    }
    let other = SecretStore::new(Arc::new(rows), loose("org-2"));
    assert!(matches!(other.load(&home), Err(SecretError::Wrap(_))));
    assert_eq!(store.load(&home).unwrap().unwrap().body.expose(), b"token");
}

fn memory() -> Memory {
    Memory {
        rows: MemorySealedRows::new(),
        wraps: memory_wraps(),
    }
}

#[test]
fn spec_dsec_001_store_memory() {
    secret_store_contract(&memory());
}

#[test]
fn spec_dsec_001_racing_writers_memory() {
    writer_race_contract(&memory());
}

#[test]
fn spec_dsec_003_racing_signers_memory() {
    signer_race_contract(&memory());
}

#[test]
fn spec_dsec_008_rotating_signer_memory() {
    rotating_signer_contract(&memory());
}

#[test]
fn spec_dsec_008_rotating_signer_sqlite() {
    rotating_signer_contract(&sqlite(&tempfile::tempdir().unwrap()));
}

#[test]
fn spec_dsec_001_store_sqlite() {
    secret_store_contract(&sqlite(&tempfile::tempdir().unwrap()));
}

#[test]
fn spec_dsec_001_racing_writers_sqlite() {
    writer_race_contract(&sqlite(&tempfile::tempdir().unwrap()));
}

#[test]
fn spec_dsec_003_racing_signers_sqlite() {
    signer_race_contract(&sqlite(&tempfile::tempdir().unwrap()));
}

#[test]
fn spec_dsec_003_a_deposed_leader_makes_no_signing_key() {
    let harness = Memory {
        rows: MemorySealedRows::new(),
        wraps: memory_wraps(),
    };
    let old = Epoch::new(1).unwrap();
    let (store, _) = harness.open(old);
    harness.open(old.next().unwrap());
    assert_eq!(
        DeploymentSigner::ensure(&store, old).err(),
        Some(SignerError::Deposed)
    );
}

#[test]
fn spec_dsec_002_another_key_does_not_read_the_rows() {
    let rows = MemorySealedRows::new();
    let epoch = Epoch::new(1).unwrap();
    rows.raise(epoch);
    let at = SecretRef::new(SecretScope::Org, "connector:c1").unwrap();
    let first = SecretStore::new(Arc::new(rows.clone()), memory_wraps());
    first
        .apply(
            epoch,
            &at,
            SecretRevision::ABSENT,
            &SecretBody::new(b"token"),
        )
        .unwrap();
    let second = SecretStore::new(Arc::new(rows), memory_wraps());
    assert!(second.load(&at).is_err());
}

struct Postgres {
    target: PostgresTarget,
    wraps: KeyWraps,
}

impl StoreHarness for Postgres {
    fn open(&self, epoch: Epoch) -> (SecretStore, Arc<dyn SealedRows>) {
        let store = SqlStore::postgres(&self.target, SCHEMA, epoch).unwrap();
        let rows: Arc<dyn SealedRows> = Arc::new(SqlSealedRows::new(store));
        (
            SecretStore::new(Arc::clone(&rows), self.wraps.clone()),
            rows,
        )
    }

    fn reader(&self) -> SecretReader {
        let reader = SqlReader::postgres(&self.target, SCHEMA).unwrap();
        SecretReader::new(Arc::new(SqlSealedReads::new(reader)), self.wraps.clone())
    }
}

#[test]
fn spec_dsec_001_store_postgres() {
    let Ok(url) = std::env::var("NESSA_POSTGRES_URL") else {
        eprintln!("NESSA_POSTGRES_URL is not set; the Postgres contract did not run");
        return;
    };
    let database = BlockingDatabase::open(&url, PoolOptions::default()).unwrap();
    for case in ["store", "signers", "writers", "rotating"] {
        let harness = Postgres {
            target: PostgresTarget {
                database: database.clone(),
                schema: format!("secrets_{case}_{}", std::process::id()),
            },
            wraps: memory_wraps(),
        };
        match case {
            "store" => secret_store_contract(&harness),
            "signers" => signer_race_contract(&harness),
            "rotating" => rotating_signer_contract(&harness),
            _ => writer_race_contract(&harness),
        }
        let refused: Result<u64, nessa_data::SqlError> =
            SqlReader::postgres(&harness.target, SCHEMA)
                .unwrap()
                .read(|tx| tx.execute("DELETE FROM secrets", nessa_data::params![]));
        assert!(refused.is_err(), "a reader's transaction cannot write");
    }
}

#[test]
fn a_secret_that_does_not_open_is_a_damaged_key_and_an_outage_is_not() {
    for damaged in [
        SecretError::Corrupt("row".into()),
        SecretError::Wrap(WrapError::Damaged("blob".into())),
    ] {
        assert!(matches!(
            SignerError::from(damaged),
            SignerError::Damaged(_)
        ));
    }
    for outage in [
        SecretError::Unavailable("down".into()),
        SecretError::Wrap(WrapError::Unavailable("down".into())),
        SecretError::Wrap(WrapError::Refused("policy".into())),
    ] {
        assert_eq!(
            SignerError::from(outage.clone()),
            SignerError::Store(outage)
        );
    }
}
