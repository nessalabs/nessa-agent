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
