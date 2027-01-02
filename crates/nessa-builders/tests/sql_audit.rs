use nessa_builders::{
    application::{Action, AuditRecord, BuildersAudit, Caller, Outcome},
    infrastructure::{SqlBuildersAudit, UnixMilliseconds, SCHEMA},
};
use nessa_data::{BlockingDatabase, Epoch, PoolOptions, PostgresTarget, SqlStore};
use std::sync::Arc;

fn sample_record(operation_id: &str) -> AuditRecord {
    AuditRecord {
        operation_id: operation_id.into(),
        request: "req-1".into(),
        caller: Caller {
            organization_id: "org-1".into(),
            principal_id: "alice".into(),
            credential_id: "cred-1".into(),
        },
        action: Action::CloseDraft {
            page: "page-1".into(),
            release: "rel-1".into(),
        },
        outcome: Outcome::Requested,
    }
}

async fn assert_builders_audit_contract(store: SqlStore) {
    let now: UnixMilliseconds = Arc::new(|| 1_700_000_000_000);
    let audit = SqlBuildersAudit::new(store, now);
    let rec = sample_record("op-1");
    audit.record(&rec).await.unwrap();
    audit.record(&rec).await.unwrap();
    audit.record(&sample_record("op-2")).await.unwrap();

    let entries = audit.entries().await.unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].0, "page-builders-op-1-requested");
    assert_eq!(entries[0].1["operationId"], "op-1");
    assert_eq!(entries[0].1["target"]["pageId"], "page-1");
    assert_eq!(entries[1].0, "page-builders-op-2-requested");
}

#[tokio::test(flavor = "multi_thread")]
async fn sql_builders_audit_persists_on_sqlite() {
    let dir = tempfile::tempdir().unwrap();
    let db_dir = dir.path().join("db");
    std::fs::create_dir(&db_dir).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&db_dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    let db_path = db_dir.join("page-builders.sqlite3");
    let retained_dir = dir.path().join("retained-audit");
    let store = SqlStore::sqlite(&db_path, SCHEMA, Epoch::new(1).unwrap()).unwrap();
    assert_builders_audit_contract(store.clone()).await;

    let now: UnixMilliseconds = Arc::new(|| 1_700_000_000_001);
    let mirrored = SqlBuildersAudit::new(store, now).with_retained_dir(retained_dir.clone());
    mirrored
        .record(&sample_record("op-retained"))
        .await
        .unwrap();
    std::fs::remove_file(&db_path).unwrap();
    let retained_file = retained_dir.join("page-builders-op-retained-requested.json");
    assert!(
        retained_file.exists(),
        "retained audit record must survive SQL store recreation"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn sql_builders_audit_persists_on_postgres() {
    let Ok(url) = std::env::var("NESSA_POSTGRES_URL") else {
        eprintln!("NESSA_POSTGRES_URL is not set; Postgres SqlBuildersAudit contract skipped");
        return;
    };
    let namespace = format!(
        "builders_audit_{}",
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
    assert_builders_audit_contract(store).await;
}
