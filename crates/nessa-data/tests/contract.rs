use nessa_data::{
    params, BlockingDatabase, Dialect, Epoch, PoolOptions, PostgresTarget, SqlError, SqlReader,
    SqlSchema, SqlStore,
};

const NEWER: SqlSchema = SqlSchema {
    name: "contract_items",
    sqlite: "PRAGMA user_version = 2;
CREATE TABLE items(id TEXT PRIMARY KEY);",
    postgres: "CREATE TABLE items(id text PRIMARY KEY);",
    steps: &[],
};

fn reader_contract(early: SqlReader, newer: SqlReader, open: &Open<'_>) {
    let count = |reader: &SqlReader| -> Result<i64, SqlError> {
        reader.read(|tx| {
            tx.query_one("SELECT count(*) FROM items", params![])?
                .get(0)
        })
    };
    assert!(matches!(count(&early), Err(SqlError::Unopened)));
    assert!(matches!(count(&newer), Err(SqlError::Unopened)));
    let store = open(epoch(1)).unwrap();
    assert_eq!(count(&early).unwrap(), 0);
    assert!(matches!(
        count(&newer),
        Err(SqlError::SchemaMismatch {
            found: 1,
            expected: 2
        })
    ));
    let absent: Result<i64, SqlError> = early.read(|tx| {
        tx.query_one("SELECT count(*) FROM no_such_table", params![])?
            .get(0)
    });
    assert!(
        matches!(absent, Err(SqlError::Unavailable(_))),
        "a table an opened store lacks is a fault, not an unopened store: {absent:?}"
    );
    assert_eq!(count(&store.reader()).unwrap(), 0);
    for reader in [&early, &store.reader()] {
        let insert = "INSERT INTO items(id, n, f) VALUES('sneaked', 1, 0) RETURNING id";
        for escape in [
            "SET TRANSACTION READ WRITE",
            "COMMIT",
            "END",
            "ROLLBACK",
            "/* */ COMMIT",
            "BEGIN",
        ] {
            let sneaked: Result<Vec<nessa_data::Row>, SqlError> = reader.read(|tx| {
                let left = tx.query(escape, params![]);
                assert!(
                    matches!(left, Err(SqlError::Invalid(_))),
                    "{escape}: {left:?}"
                );
                tx.query(insert, params![])
            });
            assert!(matches!(sneaked, Err(SqlError::Invalid(_))), "{sneaked:?}");
        }
        for write in [
            "WITH made AS (INSERT INTO items(id, n, f) VALUES('cte', 1, 0) RETURNING id) SELECT id FROM made",
            "SELECTED",
            "SELECT 1; COMMIT",
            "SELECT",
            "select id into copied from items",
        ] {
            let refused: Result<Vec<nessa_data::Row>, SqlError> =
                reader.read(|tx| tx.query(write, params![]));
            assert!(refused.is_err(), "{write}");
        }
        let lower: Result<i64, SqlError> = reader.read(|tx| {
            tx.query_one("  select count(*) FROM items", params![])?
                .get(0)
        });
        assert_eq!(lower.unwrap(), 0, "nothing a reader ran is kept");
    }
    let moved = match store.dialect() {
        Dialect::Sqlite => "PRAGMA user_version = 2",
        Dialect::Postgres => {
            "UPDATE nessa_schema_versions SET version = 2 WHERE component = 'contract_items'"
        }
    };
    store
        .write(|tx| -> Result<(), SqlError> { tx.execute_batch(moved) })
        .unwrap();
    assert!(
        matches!(
            count(&early),
            Err(SqlError::SchemaMismatch {
                found: 2,
                expected: 1
            })
        ),
        "a reader that has read before still checks the version it reads"
    );
}

const SCHEMA: SqlSchema = SqlSchema {
    name: "contract_items",
    sqlite: "PRAGMA user_version = 1;
CREATE TABLE items(id TEXT PRIMARY KEY, n INTEGER NOT NULL, b BLOB, f INTEGER NOT NULL CHECK(f IN (0, 1)));",
    postgres: "CREATE TABLE items(id text PRIMARY KEY, n bigint NOT NULL, b bytea, f bigint NOT NULL CHECK(f IN (0, 1)));",
    steps: &[],
};

fn epoch(value: u64) -> Epoch {
    Epoch::new(value).unwrap()
}

type Open<'a> = dyn Fn(Epoch) -> Result<SqlStore, SqlError> + 'a;

fn suite(open: &Open<'_>, dialect: Dialect) {
    let first = open(epoch(1)).unwrap();
    assert_eq!(first.dialect(), dialect);
    first
        .write(|tx| {
            tx.execute(
                "INSERT INTO items(id, n, b, f) VALUES(?1, ?2, ?3, ?4)",
                params!["a", 7_i64, Some(vec![1_u8, 2]), true],
            )?;
            tx.execute(
                "INSERT INTO items(id, n, b, f) VALUES(?, ?, ?, ?)",
                params!["b", 8_u32, None::<Vec<u8>>, false],
            )
        })
        .unwrap();
    let rows = first
        .read(|tx| {
            tx.query(
                "SELECT id, n, b, f FROM items WHERE n >= ?1 ORDER BY id",
                params![7_i64],
            )
        })
        .unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].get::<String>(0).unwrap(), "a");
    assert_eq!(rows[0].get::<u64>(1).unwrap(), 7);
    assert_eq!(rows[0].get::<Option<Vec<u8>>>(2).unwrap(), Some(vec![1, 2]));
    assert!(rows[0].get::<bool>(3).unwrap());
    assert_eq!(rows[1].get::<Option<Vec<u8>>>(2).unwrap(), None);

    let rolled: Result<(), SqlError> = first.write(|tx| {
        tx.execute("UPDATE items SET n = 100 WHERE id = ?1", params!["a"])?;
        Err(SqlError::Invalid("the caller changed its mind".into()))
    });
    assert!(rolled.is_err());
    let n: i64 = first
        .read(|tx| {
            tx.query_one("SELECT n FROM items WHERE id = ?1", params!["a"])?
                .get(0)
        })
        .unwrap();
    assert_eq!(n, 7, "a write whose body failed leaves nothing behind");

    let duplicate =
        first.write(|tx| tx.execute("INSERT INTO items(id, n, f) VALUES(?1, 1, 0)", params!["a"]));
    assert!(
        matches!(duplicate, Err(SqlError::Constraint(_))),
        "{duplicate:?}"
    );

    let successor = open(epoch(2)).unwrap();
    let late = first.write(|tx| tx.execute("UPDATE items SET n = 1 WHERE id = ?1", params!["a"]));
    assert!(
        matches!(late, Err(SqlError::Deposed)),
        "a deposed writer is refused: {late:?}"
    );
    let n: i64 = successor
        .read(|tx| {
            tx.query_one("SELECT n FROM items WHERE id = ?1", params!["a"])?
                .get(0)
        })
        .unwrap();
    assert_eq!(n, 7, "the deposed writer's change never landed");
    let read_by_zombie = first
        .read(|tx| tx.query("SELECT id FROM items", params![]))
        .unwrap();
    assert_eq!(read_by_zombie.len(), 2, "reads are not fenced");
    successor
        .write(|tx| tx.execute("UPDATE items SET n = 9 WHERE id = ?1", params!["a"]))
        .unwrap();

    assert!(
        matches!(open(epoch(1)).err(), Some(SqlError::Deposed)),
        "an older leader cannot raise"
    );
    let count = |tx: &mut dyn nessa_data::Tx| -> Result<i64, SqlError> {
        tx.query_one("SELECT COUNT(*) FROM items", params![])?
            .get(0)
    };
    let add = |id: &'static str| {
        successor
            .write(|tx| tx.execute("INSERT INTO items(id, n, f) VALUES(?1, 1, 0)", params![id]))
            .unwrap()
    };
    if dialect == Dialect::Postgres {
        let (before, after) = successor
            .read(|tx| {
                let before = count(tx)?;
                add("beside a read");
                Ok::<_, SqlError>((before, count(tx)?))
            })
            .unwrap();
        assert_eq!(before, after, "a read sees one moment");
        let (before, after) = successor
            .read_locking(|tx| {
                let before = count(tx)?;
                add("beside a locking read");
                Ok::<_, SqlError>((before, count(tx)?))
            })
            .unwrap();
        assert_eq!(after, before + 1, "a locking read sees what it waited for");
    }

    let missing =
        successor.read(|tx| tx.query_one("SELECT n FROM items WHERE id = ?1", params!["z"]));
    assert!(matches!(missing, Err(SqlError::NotFound)), "{missing:?}");
}

#[test]
fn a_sqlite_fence_is_read_without_raising_it() {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let path = private.join("fence.sqlite3");
    assert_eq!(SqlStore::sqlite_fence(&path).unwrap(), 0);
    drop(SqlStore::sqlite(&path, SCHEMA, epoch(4)).unwrap());
    assert_eq!(SqlStore::sqlite_fence(&path).unwrap(), 4);
    assert_eq!(SqlStore::sqlite_fence(&path).unwrap(), 4);
}

#[test]
fn a_store_killed_part_way_through_a_write_gives_its_fence_and_opens_again() {
    let directory = tempfile::tempdir().unwrap();
    let private = |name: &str| {
        let folder = directory.path().join(name);
        nessa_local_storage::create_directory(&folder).unwrap();
        folder.join("store.sqlite3")
    };
    let journal = |path: &std::path::Path| path.with_extension("sqlite3-journal");
    let (live, killed) = (private("live"), private("killed"));
    let store = SqlStore::sqlite(&live, SCHEMA, epoch(4)).unwrap();
    store
        .write(|tx| -> Result<u64, SqlError> {
            tx.execute(
                "INSERT INTO items(id, n, f) VALUES('kept', 7, 0)",
                params![],
            )
        })
        .unwrap();
    drop(store);
    let writer = nessa_data::local::rusqlite::Connection::open(&live).unwrap();
    writer
        .execute_batch(
            "PRAGMA cache_size = 1;
             BEGIN IMMEDIATE;
             UPDATE nessa_store_fence SET epoch = 9;
             UPDATE items SET n = 8;
             WITH RECURSIVE many(k) AS (SELECT 1 UNION ALL SELECT k + 1 FROM many WHERE k < 4000)
             INSERT INTO items(id, n, f) SELECT 'lost' || k, k, 0 FROM many;",
        )
        .unwrap();
    let copy = |from: &std::path::Path, to: &std::path::Path| {
        let mode = nessa_local_storage::OpenMode::CreateNew;
        let mut copied = nessa_local_storage::open(to, mode).unwrap();
        std::io::copy(&mut std::fs::File::open(from).unwrap(), &mut copied).unwrap();
    };
    copy(&live, &killed);
    copy(&journal(&live), &journal(&killed));
    drop(writer);

    assert_eq!(SqlStore::sqlite_fence(&killed).unwrap(), 4);
    let store = SqlStore::sqlite(&killed, SCHEMA, epoch(5)).unwrap();
    let rows: Vec<i64> = store
        .read(|tx| -> Result<Vec<i64>, SqlError> {
            tx.query("SELECT n FROM items", params![])?
                .iter()
                .map(|row| row.get(0))
                .collect()
        })
        .unwrap();
    assert_eq!(rows, [7]);
}

#[test]
fn sqlite_store_keeps_the_contract() {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let path = private.join("contract.sqlite3");
    suite(
        &|epoch| SqlStore::sqlite(&path, SCHEMA, epoch),
        Dialect::Sqlite,
    );
}

#[test]
fn postgres_store_keeps_the_contract() {
    let Ok(url) = std::env::var("NESSA_POSTGRES_URL") else {
        eprintln!("NESSA_POSTGRES_URL is not set; the Postgres contract did not run");
        return;
    };
    let schema = format!("contract_{}", std::process::id());
    let target = PostgresTarget {
        database: BlockingDatabase::open(&url, PoolOptions::default()).unwrap(),
        schema,
    };
    let unopened = PostgresTarget {
        database: target.database.clone(),
        schema: format!("contract_reader_{}", std::process::id()),
    };
    reader_contract(
        SqlReader::postgres(&unopened, SCHEMA).unwrap(),
        SqlReader::postgres(&unopened, NEWER).unwrap(),
        &|epoch| SqlStore::postgres(&unopened, SCHEMA, epoch),
    );
    suite(
        &|epoch| SqlStore::postgres(&target, SCHEMA, epoch),
        Dialect::Postgres,
    );
    let store = SqlStore::postgres(&target, SCHEMA, epoch(3)).unwrap();
    let swallowed: Result<(), SqlError> = store.write(|tx| {
        let _ = tx.execute("INSERT INTO items(id, n, f) VALUES('a', 1, 0)", params![]);
        tx.execute("UPDATE items SET n = 2 WHERE id = 'a'", params![])?;
        Ok(())
    });
    assert!(
        swallowed.is_err(),
        "Postgres cannot go on after a failed statement"
    );
}

#[test]
fn spec_dsec_004_a_reader_neither_writes_nor_opens_the_store() {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let path = private.join("reader.sqlite3");
    let fresh = private.join("fresh.sqlite3");
    reader_contract(
        SqlReader::sqlite(&fresh, SCHEMA).unwrap(),
        SqlReader::sqlite(&fresh, NEWER).unwrap(),
        &|epoch| SqlStore::sqlite(&fresh, SCHEMA, epoch),
    );
    let early = nessa_data::SqlReader::sqlite(&path, SCHEMA).unwrap();
    let unopened: Result<i64, SqlError> =
        early.read(|tx| tx.query_one("SELECT n FROM items", params![])?.get(0));
    assert!(matches!(unopened, Err(SqlError::Unopened)), "{unopened:?}");
    let store = SqlStore::sqlite(&path, SCHEMA, epoch(4)).unwrap();
    store
        .write(|tx| -> Result<u64, SqlError> {
            tx.execute("INSERT INTO items(id, n, f) VALUES('r', 7, 0)", params![])
        })
        .unwrap();
    let reader = nessa_data::SqlReader::sqlite(&path, SCHEMA).unwrap();
    let read = |reader: &nessa_data::SqlReader| -> i64 {
        reader
            .read(|tx| -> Result<i64, SqlError> {
                tx.query_one("SELECT n FROM items WHERE id = ?1", params!["r"])?
                    .get(0)
            })
            .unwrap()
    };
    assert_eq!(read(&reader), 7);
    let refused: Result<u64, SqlError> =
        reader.read(|tx| tx.execute("UPDATE items SET n = 8 WHERE id = 'r'", params![]));
    assert!(matches!(refused, Err(SqlError::Invalid(_))), "{refused:?}");
    let sneaked: Result<Vec<nessa_data::Row>, SqlError> = reader.read(|tx| {
        tx.query(
            "UPDATE items SET n = 8 WHERE id = 'r' RETURNING n",
            params![],
        )
    });
    assert!(sneaked.is_err(), "a reader's connection cannot write");
    assert_eq!(read(&early), 7);
    let shared = store.reader();
    assert_eq!(read(&shared), 7);
    let through: Result<u64, SqlError> =
        shared.read(|tx| tx.execute("DELETE FROM items", params![]));
    assert!(matches!(through, Err(SqlError::Invalid(_))), "{through:?}");
    let replaced = private.join("replaced.sqlite3");
    let seen = SqlReader::sqlite(&replaced, SCHEMA).unwrap();
    let rows = |reader: &SqlReader| -> Result<i64, SqlError> {
        reader.read(|tx| {
            tx.query_one("SELECT count(*) FROM items", params![])?
                .get(0)
        })
    };
    let before = SqlStore::sqlite(&replaced, SCHEMA, epoch(1)).unwrap();
    before
        .write(|tx| -> Result<u64, SqlError> {
            tx.execute("INSERT INTO items(id, n, f) VALUES('old', 1, 0)", params![])
        })
        .unwrap();
    assert_eq!(rows(&seen).unwrap(), 1);
    drop(before);
    for suffix in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(private.join(format!("replaced.sqlite3{suffix}")));
    }
    assert!(matches!(rows(&seen), Err(SqlError::Unopened)));
    let after = SqlStore::sqlite(&replaced, SCHEMA, epoch(1)).unwrap();
    assert_eq!(
        rows(&seen).unwrap(),
        0,
        "a reader reads the file that is there"
    );
    drop(after);
    drop(SqlStore::sqlite(&path, SCHEMA, epoch(9)).unwrap());
    assert_eq!(read(&reader), 7);
    assert_eq!(SqlStore::sqlite_fence(&path).unwrap(), 9);
}

#[cfg(unix)]
#[test]
fn spec_dsec_004_a_reader_opens_a_store_under_a_linked_directory_but_not_a_linked_file() {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let path = private.join("linked.sqlite3");
    let store = SqlStore::sqlite(&path, SCHEMA, epoch(2)).unwrap();
    store
        .write(|tx| -> Result<u64, SqlError> {
            tx.execute("INSERT INTO items(id, n, f) VALUES('l', 5, 0)", params![])
        })
        .unwrap();
    let linked_directory = directory.path().join("through");
    std::os::unix::fs::symlink(&private, &linked_directory).unwrap();
    let read = |path: &std::path::Path| -> Result<i64, SqlError> {
        SqlReader::sqlite(path, SCHEMA).unwrap().read(|tx| {
            tx.query_one("SELECT n FROM items WHERE id = ?1", params!["l"])?
                .get(0)
        })
    };
    assert_eq!(read(&linked_directory.join("linked.sqlite3")).unwrap(), 5);
    let linked_file = private.join("alias.sqlite3");
    std::os::unix::fs::symlink(&path, &linked_file).unwrap();
    let refused = read(&linked_file);
    assert!(
        matches!(refused, Err(SqlError::Unavailable(_))),
        "{refused:?}"
    );
}

#[test]
fn spec_data_004_a_panic_inside_a_transaction_undoes_it_and_leaves_the_store_usable() {
    use std::panic::{catch_unwind, AssertUnwindSafe};
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("store/panicked.sqlite3");
    nessa_local_storage::create_directory(path.parent().unwrap()).unwrap();
    let store = SqlStore::sqlite(&path, SCHEMA, epoch(1)).unwrap();
    let put = |id: &str| -> Result<u64, SqlError> {
        store.write(|tx| tx.execute("INSERT INTO items(id, n, f) VALUES(?1, 1, 0)", params![id]))
    };
    let count = || -> Result<i64, SqlError> {
        store.read(|tx| {
            tx.query_one("SELECT count(*) FROM items", params![])?
                .get(0)
        })
    };
    put("before").unwrap();
    assert!(catch_unwind(AssertUnwindSafe(|| {
        store.write(|tx| -> Result<(), SqlError> {
            tx.execute(
                "INSERT INTO items(id, n, f) VALUES(?1, 1, 0)",
                params!["half"],
            )?;
            panic!("one crash in the middle of a write")
        })
    }))
    .is_err());
    assert_eq!(count().unwrap(), 1);
    assert!(catch_unwind(AssertUnwindSafe(|| {
        store.read(|_| -> Result<(), SqlError> { panic!("one crash in a read") })
    }))
    .is_err());
    put("after").unwrap();
    assert_eq!(count().unwrap(), 2);
    SqlStore::sqlite(&path, SCHEMA, epoch(2)).unwrap();
    assert!(catch_unwind(AssertUnwindSafe(|| {
        store.read(|_| -> Result<(), SqlError> { panic!("one crash in a read") })
    }))
    .is_err());
    assert!(
        matches!(put("deposed"), Err(SqlError::Deposed)),
        "a store that goes on after a panic still answers to its fence"
    );
}
