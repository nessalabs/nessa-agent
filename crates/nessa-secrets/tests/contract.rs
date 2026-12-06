use std::{path::PathBuf, sync::Arc};

use nessa_deployment::Epoch;
use nessa_secrets::{
    application::{
        contract_tests::{
            key_wrap_contract, secret_store_contract, signer_race_contract, StoreHarness,
        },
        DeploymentSigner, KeyWrap, KeyWraps, SealedRows, SecretReader, SecretStore, SignerError,
    },
    infrastructure::{
        FileKeyWrap, MemoryKeyWrap, MemorySealedRows, SqlSealedReads, SqlSealedRows, SCHEMA,
    },
    ScopeClass, SecretBody, SecretRef, SecretRevision, SecretScope,
};
use nessa_sql::{BlockingDatabase, PoolOptions, PostgresTarget, SqlReader, SqlStore};

fn memory_wraps() -> KeyWraps {
    KeyWraps::new(
        Arc::new(MemoryKeyWrap::generate(ScopeClass::Org, "org-1").unwrap()),
        Arc::new(MemoryKeyWrap::generate(ScopeClass::Cell, "cell-1").unwrap()),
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

    fn public_reader(&self) -> SecretReader {
        SecretReader::public_only(Arc::new(self.rows.clone()))
    }
}

struct Sqlite {
    path: PathBuf,
    keys: PathBuf,
}

impl Sqlite {
    fn wraps(&self) -> KeyWraps {
        KeyWraps::new(
            Arc::new(FileKeyWrap::open(&self.keys, ScopeClass::Org, "org-1").unwrap()),
            Arc::new(FileKeyWrap::open(&self.keys, ScopeClass::Cell, "cell-1").unwrap()),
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
        let reader = SqlReader::sqlite(&self.path).unwrap();
        SecretReader::new(Arc::new(SqlSealedReads::new(reader)), self.wraps())
    }

    fn public_reader(&self) -> SecretReader {
        let reader = SqlReader::sqlite(&self.path).unwrap();
        SecretReader::public_only(Arc::new(SqlSealedReads::new(reader)))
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
fn the_memory_key_wraps_keep_the_contract() {
    key_wrap_contract(
        Arc::new(MemoryKeyWrap::generate(ScopeClass::Org, "org-1").unwrap()),
        Arc::new(MemoryKeyWrap::generate(ScopeClass::Cell, "cell-1").unwrap()),
    );
}

#[test]
fn the_file_key_wraps_keep_the_contract() {
    let directory = tempfile::tempdir().unwrap();
    let keys = private(&directory);
    key_wrap_contract(
        Arc::new(FileKeyWrap::open(&keys, ScopeClass::Org, "org-1").unwrap()),
        Arc::new(FileKeyWrap::open(&keys, ScopeClass::Cell, "cell-1").unwrap()),
    );
}

#[test]
fn a_key_file_is_made_once_and_opens_what_an_earlier_open_wrapped() {
    let directory = tempfile::tempdir().unwrap();
    let keys = private(&directory);
    let at = SecretRef::new(SecretScope::Org, "model-key:team:anthropic").unwrap();
    let context = nessa_secrets::application::WrapContext::of(&at);
    let key = nessa_secrets::application::DataKey::generate().unwrap();
    let first = FileKeyWrap::open(&keys, ScopeClass::Org, "org-1").unwrap();
    let wrapped = first.wrap(&context, &key).unwrap();
    let second = FileKeyWrap::open(&keys, ScopeClass::Org, "org-1").unwrap();
    assert_eq!(
        second.unwrap(&context, &wrapped).unwrap().expose(),
        key.expose()
    );
    let other = FileKeyWrap::open(&keys, ScopeClass::Org, "org-2").unwrap();
    assert!(other.unwrap(&context, &wrapped).is_err());
}

#[test]
fn the_memory_store_keeps_the_contract() {
    secret_store_contract(&Memory {
        rows: MemorySealedRows::new(),
        wraps: memory_wraps(),
    });
    signer_race_contract(&Memory {
        rows: MemorySealedRows::new(),
        wraps: memory_wraps(),
    });
}

#[test]
fn the_sqlite_store_keeps_the_contract() {
    let directory = tempfile::tempdir().unwrap();
    secret_store_contract(&sqlite(&directory));
    let directory = tempfile::tempdir().unwrap();
    signer_race_contract(&sqlite(&directory));
}

#[test]
fn a_deposed_leader_makes_no_signing_key() {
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
fn a_store_opened_with_another_key_does_not_read_the_rows() {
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
            &SecretBody::secret(b"token"),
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
        let reader = SqlReader::postgres(&self.target);
        SecretReader::new(Arc::new(SqlSealedReads::new(reader)), self.wraps.clone())
    }

    fn public_reader(&self) -> SecretReader {
        SecretReader::public_only(Arc::new(SqlSealedReads::new(SqlReader::postgres(
            &self.target,
        ))))
    }
}

#[test]
fn the_postgres_store_keeps_the_contract() {
    let Ok(url) = std::env::var("NESSA_POSTGRES_URL") else {
        eprintln!("NESSA_POSTGRES_URL is not set; the Postgres contract did not run");
        return;
    };
    let database = BlockingDatabase::open(&url, PoolOptions::default()).unwrap();
    for case in ["store", "race"] {
        let harness = Postgres {
            target: PostgresTarget {
                database: database.clone(),
                schema: format!("secrets_{case}_{}", std::process::id()),
            },
            wraps: memory_wraps(),
        };
        match case {
            "store" => secret_store_contract(&harness),
            _ => signer_race_contract(&harness),
        }
        let refused: Result<u64, nessa_sql::SqlError> = SqlReader::postgres(&harness.target)
            .read(|tx| tx.execute("DELETE FROM secrets", nessa_sql::params![]));
        assert!(refused.is_err(), "a reader's transaction cannot write");
    }
}
