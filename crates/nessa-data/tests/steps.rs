use nessa_data::{
    local::{DatabaseKey, OpenError},
    params, BlockingDatabase, Epoch, PoolOptions, PostgresTarget, SqlError, SqlReader, SqlSchema,
    SqlStep, SqlStore,
};
use std::{path::PathBuf, sync::Arc, time::Duration};

const FIRST: SqlSchema = SqlSchema {
    name: "step_items",
    sqlite: "PRAGMA user_version = 1;
CREATE TABLE items(id TEXT PRIMARY KEY);",
    postgres: "CREATE TABLE items(id text PRIMARY KEY);",
    steps: &[],
};

const TO_SECOND: SqlStep = SqlStep {
    from: 1,
    sqlite: "ALTER TABLE items ADD COLUMN n INTEGER NOT NULL DEFAULT 5;
PRAGMA user_version = 2;",
    postgres: "ALTER TABLE items ADD COLUMN n bigint NOT NULL DEFAULT 5;",
};

const THIRD: SqlSchema = SqlSchema {
    name: "step_items",
    sqlite: "PRAGMA user_version = 3;
CREATE TABLE items(id TEXT PRIMARY KEY, n INTEGER NOT NULL DEFAULT 5, note TEXT);
CREATE TABLE seen(epoch INTEGER NOT NULL);",
    postgres: "CREATE TABLE items(id text PRIMARY KEY, n bigint NOT NULL DEFAULT 5, note text);
CREATE TABLE seen(epoch bigint NOT NULL);",
    steps: &[
        TO_SECOND,
        SqlStep {
            from: 2,
            sqlite: "ALTER TABLE items ADD COLUMN note TEXT;
CREATE TABLE seen(epoch INTEGER NOT NULL);
INSERT INTO seen SELECT epoch FROM nessa_store_fence;
PRAGMA user_version = 3;",
            postgres: "ALTER TABLE items ADD COLUMN note text;
CREATE TABLE seen(epoch bigint NOT NULL);
INSERT INTO seen SELECT epoch FROM nessa_store_fence;",
        },
    ],
};

const BROKEN: SqlSchema = SqlSchema {
    steps: &[
        TO_SECOND,
        SqlStep {
            from: 2,
            sqlite: "ALTER TABLE items ADD COLUMN n TEXT;
PRAGMA user_version = 3;",
            postgres: "ALTER TABLE items ADD COLUMN n text;",
        },
    ],
    ..THIRD
};

fn epoch(value: u64) -> Epoch {
    Epoch::new(value).unwrap()
}

type Open<'a> = dyn Fn(SqlSchema, u64) -> Result<SqlStore, SqlError> + Sync + 'a;
type Read<'a> = dyn Fn(SqlSchema) -> SqlReader + 'a;

fn ids(store: &SqlStore) -> Vec<String> {
    store
        .read(|tx| {
            tx.query("SELECT id FROM items ORDER BY id", params![])?
                .iter()
                .map(|row| row.get(0))
                .collect::<Result<_, SqlError>>()
        })
        .unwrap()
}

fn add(store: &SqlStore, id: &str) -> Result<u64, SqlError> {
    store.write(|tx| tx.execute("INSERT INTO items(id) VALUES(?1)", params![id]))
}

fn current(reader: &SqlReader) -> Result<i64, SqlError> {
    reader.read(|tx| {
        tx.query_one("SELECT count(*) FROM items", params![])?
            .get(0)
    })
}

fn suite(open: &Open<'_>, read: &Read<'_>) {
    let old = open(FIRST, 2).unwrap();
    add(&old, "kept").unwrap();

    for schema in [THIRD, BROKEN, FIRST] {
        assert!(matches!(open(schema, 1).err(), Some(SqlError::Deposed)));
    }
    assert_eq!(current(&read(FIRST)).unwrap(), 1);

    let failed = open(BROKEN, 3).err();
    assert!(
        matches!(
            failed,
            Some(
                SqlError::Upgrade { from: 2, .. }
                    | SqlError::Open(OpenError::Upgrade { from: 2, .. })
            )
        ),
        "{failed:?}"
    );
    assert_eq!(current(&read(FIRST)).unwrap(), 1);
    add(&old, "after a failed upgrade").unwrap();

    let new = std::thread::scope(|scope| {
        let upgrade = old
            .write(|tx| -> Result<_, SqlError> {
                let upgrade = scope.spawn(|| open(THIRD, 3));
                std::thread::sleep(Duration::from_millis(300));
                assert!(!upgrade.is_finished());
                tx.execute(
                    "INSERT INTO items(id) VALUES(?1)",
                    params!["during the upgrade"],
                )?;
                Ok(upgrade)
            })
            .unwrap();
        upgrade.join().unwrap().unwrap()
    });
    assert_eq!(
        ids(&new),
        ["after a failed upgrade", "during the upgrade", "kept"]
    );
    let seen: i64 = new
        .read(|tx| tx.query_one("SELECT epoch FROM seen", params![])?.get(0))
        .unwrap();
    assert_eq!(seen, 3);
    let filled: i64 = new
        .read(|tx| {
            tx.query_one("SELECT n FROM items WHERE id = ?1", params!["kept"])?
                .get(0)
        })
        .unwrap();
    assert_eq!(filled, 5);
    assert!(matches!(
        current(&read(FIRST)),
        Err(SqlError::SchemaMismatch {
            found: 3,
            expected: 1
        })
    ));
    assert_eq!(current(&read(THIRD)).unwrap(), 3);
    assert!(matches!(add(&old, "late"), Err(SqlError::Deposed)));

    drop(new);
    assert_eq!(ids(&open(THIRD, 3).unwrap()).len(), 3);
    for at in [1, 4] {
        let older_build = open(FIRST, at).err();
        assert!(
            matches!(
                older_build,
                Some(
                    SqlError::SchemaMismatch { found: 3, .. }
                        | SqlError::Open(OpenError::Version { found: 3, .. })
                )
            ),
            "{older_build:?}"
        );
    }
    assert_eq!(current(&read(THIRD)).unwrap(), 3);
    add(
        &open(THIRD, 3).unwrap(),
        "the refused opener raised nothing",
    )
    .unwrap();
}

fn private(directory: &tempfile::TempDir) -> PathBuf {
    let folder = directory.path().join("private");
    nessa_local_storage::create_directory(&folder).unwrap();
    folder.join("steps.sqlite3")
}

#[test]
fn spec_data_002_sqlite_store_is_brought_forward_and_fenced() {
    let directory = tempfile::tempdir().unwrap();
    let path = private(&directory);
    suite(
        &|schema, at| SqlStore::sqlite(&path, schema, epoch(at)),
        &|schema| SqlReader::sqlite(&path, schema).unwrap(),
    );
}

#[test]
fn spec_data_002_postgres_store_is_brought_forward_and_fenced() {
    let Ok(url) = std::env::var("NESSA_POSTGRES_URL") else {
        eprintln!("NESSA_POSTGRES_URL is not set; the Postgres steps did not run");
        return;
    };
    let target = PostgresTarget {
        database: BlockingDatabase::open(&url, PoolOptions::default()).unwrap(),
        schema: format!("steps_{}", std::process::id()),
    };
    suite(
        &|schema, at| SqlStore::postgres(&target, schema, epoch(at)),
        &|schema| SqlReader::postgres(&target, schema).unwrap(),
    );
}

#[test]
fn spec_data_003_steps_that_fall_short_are_refused_before_a_file_is_made() {
    let directory = tempfile::tempdir().unwrap();
    let path = private(&directory);
    let short = SqlSchema {
        steps: &[TO_SECOND],
        ..THIRD
    };
    assert!(matches!(
        SqlStore::sqlite(&path, short, epoch(1)).err(),
        Some(SqlError::Invalid(_))
    ));
    assert!(!path.exists());
}

#[test]
fn spec_data_004_encrypted_store_converts_a_plain_older_file() {
    let directory = tempfile::tempdir().unwrap();
    let path = private(&directory);
    let key = || Arc::new(DatabaseKey::new([7; 32]));
    let plain = SqlStore::sqlite(&path, FIRST, epoch(2)).unwrap();
    add(&plain, "readable-before").unwrap();
    let encrypted = |at, key| SqlStore::sqlite_encrypted(&path, THIRD, epoch(at), key);

    assert!(matches!(encrypted(1, key()).err(), Some(SqlError::Deposed)));
    assert_eq!(
        current(&SqlReader::sqlite(&path, FIRST).unwrap()).unwrap(),
        1
    );

    let store = encrypted(3, key()).unwrap();
    assert_eq!(ids(&store), ["readable-before"]);
    assert!(matches!(add(&plain, "late"), Err(SqlError::Deposed)));
    drop(plain);
    assert_eq!(current(&store.reader()).unwrap(), 1);
    drop(store);

    let bytes = std::fs::read(&path).unwrap();
    assert!(!bytes.windows(8).any(|part| part == b"readable"));
    assert!(SqlStore::sqlite(&path, THIRD, epoch(4)).is_err());
    assert!(encrypted(4, Arc::new(DatabaseKey::new([8; 32]))).is_err());
    assert_eq!(bytes, std::fs::read(&path).unwrap());
    assert!(matches!(encrypted(2, key()).err(), Some(SqlError::Deposed)));
    assert_eq!(ids(&encrypted(3, key()).unwrap()), ["readable-before"]);
}
