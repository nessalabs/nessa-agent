//! The port's shared contract on this crate's memory and SQLite stores.

use nessa_agent_engine::agent_execution::sessions::{
    contract_tests::{
        saved_session_contract, session_storage_contract, HarnessFuture, StorageFaults,
        StorageHarness,
    },
    SessionStorage,
};
use nessa_session_store::{InMemoryStorage, RecordStorage};
use rusqlite::Connection;
use std::{any::Any, path::PathBuf, sync::Arc};

struct Memory(Arc<InMemoryStorage>);

impl StorageHarness for Memory {
    fn open(&self) -> HarnessFuture<'_, Arc<dyn SessionStorage>> {
        Box::pin(async { self.0.clone() as Arc<dyn SessionStorage> })
    }
}

struct Sqlite(PathBuf);

impl Sqlite {
    fn database(&self) -> Connection {
        Connection::open(self.0.join("records.sqlite3")).unwrap()
    }
}

impl StorageHarness for Sqlite {
    fn open(&self) -> HarnessFuture<'_, Arc<dyn SessionStorage>> {
        Box::pin(async {
            let storage = RecordStorage::new(&self.0).unwrap();
            storage.initialize().await.unwrap();
            Arc::new(storage) as Arc<dyn SessionStorage>
        })
    }
}

impl StorageFaults for Sqlite {
    fn refuse_after(&self, count: u64) -> HarnessFuture<'_, ()> {
        Box::pin(async move {
            let database = self.database();
            let rows: u32 = database
                .query_row("SELECT count(*) FROM event_records", [], |row| row.get(0))
                .unwrap();
            database
                .execute_batch(&format!(
                    "CREATE TRIGGER contract_refusal BEFORE INSERT ON event_records \
                     WHEN (SELECT count(*) FROM event_records) >= {} \
                     BEGIN SELECT RAISE(ABORT, 'contract refusal'); END;",
                    u64::from(rows) + count
                ))
                .unwrap();
        })
    }

    fn accept(&self) -> HarnessFuture<'_, ()> {
        Box::pin(async {
            self.database()
                .execute_batch("DROP TRIGGER contract_refusal;")
                .unwrap();
        })
    }

    fn hold(&self) -> HarnessFuture<'_, Box<dyn Any + Send>> {
        Box::pin(async {
            let database = self.database();
            database.execute_batch("BEGIN IMMEDIATE;").unwrap();
            Box::new(database) as Box<dyn Any + Send>
        })
    }

    fn damage_last(&self) -> HarnessFuture<'_, ()> {
        Box::pin(async {
            let changed = self
                .database()
                .execute(
                    "UPDATE event_records SET payload=X'00' \
                     WHERE rowid=(SELECT max(rowid) FROM event_records)",
                    [],
                )
                .unwrap();
            assert_eq!(changed, 1);
        })
    }
}

#[tokio::test]
async fn the_memory_store_keeps_the_session_storage_contract() {
    session_storage_contract(&Memory(Arc::new(InMemoryStorage::new()))).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_sqlite_store_keeps_the_session_storage_contract() {
    let directory = tempfile::tempdir().unwrap();
    let store = Sqlite(directory.path().join("sessions"));
    session_storage_contract(&store).await;
    saved_session_contract(&store, &store).await;
}
