use nessa_data::{BlockingDatabase, Epoch, PoolOptions, PostgresTarget, SqlStore};
use nessa_publish::{
    application::{AuditRecord, By, Caller, Outcome, PageAct, PagesAudit},
    infrastructure::{SqlPagesAudit, UnixMilliseconds, SCHEMA},
};
use std::sync::Arc;

fn sample_record(operation: &str, page: &str) -> AuditRecord {
    AuditRecord {
        operation: operation.into(),
        account: "acct-1".into(),
        page: Some(page.into()),
        decided_on: Some(1),
        found: None,
        caller: Caller {
            organization: "org-1".into(),
            principal: "alice".into(),
            credential: "cred-1".into(),
            by: By::Person,
        },
        act: PageAct::TakeDown,
        outcome: Outcome::Requested,
    }
}

async fn assert_audit_contract(store: SqlStore) {
    use std::sync::atomic::{AtomicU64, Ordering};
    let tick = Arc::new(AtomicU64::new(1_700_000_000_000));
    let now: UnixMilliseconds = Arc::new(move || tick.fetch_add(1, Ordering::SeqCst));
    let audit = SqlPagesAudit::new(store, now);
    audit
        .record(&sample_record("op-1", "page-1"))
        .await
        .unwrap();
    audit
        .record(&sample_record("op-2", "page-2"))
        .await
        .unwrap();

    let entries = audit.entries().await.unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].1["operationId"], "op-1");
    assert_eq!(entries[0].1["page"], "page-1");
    assert_eq!(entries[0].1["act"]["name"], "takeDown");
    assert_eq!(entries[0].1["outcome"]["state"], "requested");
    assert_eq!(entries[1].1["operationId"], "op-2");
}

#[tokio::test(flavor = "multi_thread")]
async fn sql_pages_audit_persists_on_sqlite() {
    let dir = tempfile::tempdir().unwrap();
    let db_dir = dir.path().join("db");
    std::fs::create_dir(&db_dir).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&db_dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    let store = SqlStore::sqlite(
        &db_dir.join("pages.sqlite3"),
        SCHEMA,
        Epoch::new(1).unwrap(),
    )
    .unwrap();
    assert_audit_contract(store).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn sql_pages_audit_persists_on_postgres() {
    let Ok(url) = std::env::var("NESSA_POSTGRES_URL") else {
        eprintln!("NESSA_POSTGRES_URL is not set; Postgres SqlPagesAudit contract skipped");
        return;
    };
    let namespace = format!(
        "pages_audit_{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let store = tokio::task::spawn_blocking(move || {
        let target = PostgresTarget {
            database: BlockingDatabase::open(&url, PoolOptions::default()).unwrap(),
            schema: namespace,
        };
        SqlStore::postgres(&target, SCHEMA, Epoch::new(1).unwrap()).unwrap()
    })
    .await
    .unwrap();
    assert_audit_contract(store).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn migrate_legacy_sqlite_imports_v1_pages_database() {
    use nessa_data::local::{open as open_local, Schema as LocalSchema};
    use nessa_publish::infrastructure::migrate_legacy_sqlite;

    let v1_sql = "PRAGMA user_version = 1;
CREATE TABLE pages (
    account TEXT NOT NULL,
    artifact TEXT NOT NULL,
    making TEXT,
    page TEXT,
    kind TEXT NOT NULL,
    access TEXT NOT NULL,
    moving TEXT,
    chosen_by TEXT NOT NULL,
    was_public INTEGER NOT NULL,
    owner TEXT NOT NULL,
    role TEXT NOT NULL,
    PRIMARY KEY (account, artifact),
    UNIQUE (account, page),
    CHECK ((making IS NULL) <> (page IS NULL))
) STRICT;
CREATE TABLE requests (
    request TEXT PRIMARY KEY,
    account TEXT NOT NULL,
    input TEXT NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('new', 'switching', 'published', 'refused')),
    page TEXT,
    revision INTEGER,
    release TEXT,
    from_draft INTEGER NOT NULL DEFAULT 0 CHECK (from_draft IN (0, 1)),
    version INTEGER,
    live_before INTEGER,
    moved INTEGER,
    CHECK ((state IN ('switching', 'published')) = (page IS NOT NULL)),
    CHECK ((page IS NULL) = (revision IS NULL) AND (page IS NULL) = (release IS NULL))
) STRICT;
CREATE TABLE releases (
    account TEXT NOT NULL,
    page TEXT NOT NULL,
    release TEXT NOT NULL,
    artifact TEXT NOT NULL,
    version INTEGER NOT NULL,
    note TEXT,
    PRIMARY KEY (account, page, release)
) STRICT;
CREATE TABLE seen (
    account TEXT PRIMARY KEY,
    count INTEGER NOT NULL
) STRICT;";

    let dir = tempfile::tempdir().unwrap();
    let legacy_dir = dir.path().join("legacy");
    let store_dir = dir.path().join("store");
    std::fs::create_dir(&legacy_dir).unwrap();
    std::fs::create_dir(&store_dir).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&legacy_dir, std::fs::Permissions::from_mode(0o700)).unwrap();
        std::fs::set_permissions(&store_dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    let legacy_path = legacy_dir.join("pages.sqlite3");
    {
        let conn = open_local(&legacy_path, &LocalSchema::new(v1_sql).unwrap()).unwrap();
        conn.execute(
            "INSERT INTO seen (account, count) VALUES ('acct-v1', 3)",
            [],
        )
        .unwrap();
    }
    let store_path = store_dir.join("pages.sqlite3");
    let store = SqlStore::sqlite(&store_path, SCHEMA, Epoch::new(1).unwrap()).unwrap();
    assert!(migrate_legacy_sqlite(&store, &legacy_path, &store_path).unwrap());
    let imported: i64 = store
        .read(|tx| {
            let row = tx.query_one(
                "SELECT count FROM seen WHERE account = ?",
                nessa_data::params!["acct-v1"],
            )?;
            row.get(0)
        })
        .unwrap();
    assert_eq!(imported, 3);
}
