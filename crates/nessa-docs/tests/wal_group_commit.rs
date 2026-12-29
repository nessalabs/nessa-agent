use nessa_data::{BlockingDatabase, Epoch, PoolOptions, PostgresTarget, SqlStore};
use nessa_docs::{
    application::{DocLog, DocLogError, LogEntry},
    domain::{DocId, SessionNumber},
    infrastructure::{OsDraws, SqlDocLog, SCHEMA},
};
use std::sync::Arc;

fn simple_entry(head: u64, payload: &[u8]) -> LogEntry {
    LogEntry {
        head,
        change: Some(payload.to_vec()),
        author: None,
        request: None,
        answer: None,
        thread: None,
        at_ms: 1_000 + head,
        owes: Vec::new(),
        version: None,
    }
}

async fn run_group_commit_isolation_check(log: Arc<SqlDocLog>, prefix: &str) {
    let mut healthy = Vec::new();
    for idx in 0..16 {
        let doc = DocId::new(format!("{prefix}-ok-{idx}"));
        let claimed = log.claim(&doc).await.unwrap();
        healthy.push((doc, claimed.session));
    }
    let superseded_doc = DocId::new(format!("{prefix}-superseded"));
    let first_claim = log.claim(&superseded_doc).await.unwrap();
    let _second_claim = log.claim(&superseded_doc).await.unwrap();

    let dropped_doc = DocId::new(format!("{prefix}-dropped"));
    let dropped_claim = log.claim(&dropped_doc).await.unwrap();
    log.drop_doc(&dropped_doc).await.unwrap();

    let mut handles = Vec::new();
    for (idx, (doc, session)) in healthy.iter().cloned().enumerate() {
        let log = log.clone();
        handles.push(tokio::spawn(async move {
            let payload = format!("payload-{idx}");
            let res = log
                .write(&doc, session, simple_entry(1, payload.as_bytes()))
                .await;
            (doc, res)
        }));
    }
    {
        let log = log.clone();
        let doc = superseded_doc.clone();
        handles.push(tokio::spawn(async move {
            let res = log
                .write(&doc, first_claim.session, simple_entry(1, b"stale"))
                .await;
            (doc, res)
        }));
    }
    {
        let log = log.clone();
        let doc = dropped_doc.clone();
        handles.push(tokio::spawn(async move {
            let res = log
                .write(&doc, dropped_claim.session, simple_entry(1, b"gone"))
                .await;
            (doc, res)
        }));
    }

    for handle in handles {
        let (doc, res) = handle.await.unwrap();
        if doc == superseded_doc {
            assert_eq!(res, Err(DocLogError::Superseded));
        } else if doc == dropped_doc {
            assert_eq!(res, Err(DocLogError::Gone));
        } else {
            assert_eq!(res, Ok(()), "healthy doc {doc} failed: {res:?}");
        }
    }

    for (idx, (doc, _)) in healthy.into_iter().enumerate() {
        let reclaimed = log.claim(&doc).await.unwrap();
        assert_eq!(reclaimed.head, 1);
        assert_eq!(reclaimed.changes.len(), 1);
        assert_eq!(
            reclaimed.changes[0].change,
            format!("payload-{idx}").as_bytes()
        );
    }
}

#[tokio::test]
async fn sqlite_group_commit_isolates_per_doc_errors() {
    let dir = tempfile::tempdir().unwrap();
    let db_dir = dir.path().join("db");
    std::fs::create_dir(&db_dir).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&db_dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    let store = SqlStore::sqlite(
        &db_dir.join("live-docs.sqlite3"),
        SCHEMA,
        Epoch::new(1).unwrap(),
    )
    .unwrap();
    let log = Arc::new(SqlDocLog::new(store, Arc::new(OsDraws)));
    run_group_commit_isolation_check(log, "sqlite-gc").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn postgres_group_commit_isolates_per_doc_errors() {
    let Ok(url) = std::env::var("NESSA_POSTGRES_URL") else {
        return;
    };
    let namespace = format!(
        "wal_gc_{}",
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
    let log = Arc::new(SqlDocLog::new(store, Arc::new(OsDraws)));
    run_group_commit_isolation_check(log.clone(), "pg-gc").await;

    let bogus = DocId::new("pg-gc-never-claimed");
    assert_eq!(
        log.write(&bogus, SessionNumber::new(1), simple_entry(1, b"x"))
            .await,
        Err(DocLogError::Superseded)
    );
}
