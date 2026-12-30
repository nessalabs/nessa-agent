use nessa_data::{BlockingDatabase, Epoch, PoolOptions, PostgresTarget, SqlStore};
use nessa_docs::{
    application::{DocLeases, DocLog},
    domain::{DocId, LeaseEpoch, LeaseRefusal, WorkerId, WorkerIdError, MAX_WORKER_ID_BYTES},
    infrastructure::{OsDraws, SqlDocLog, SCHEMA},
    stand_ins::MemoryDocLeases,
};
use std::sync::Arc;

async fn assert_doc_leases_contract(leases: &dyn DocLeases, doc_prefix: &str) {
    let doc = DocId::new(format!("{doc_prefix}-doc-1"));
    let worker_a = WorkerId::new("worker-a").unwrap();
    let worker_b = WorkerId::new("worker-b").unwrap();

    assert_eq!(
        leases.acquire(&doc, &worker_a, 1_000, 0).await,
        Err(LeaseRefusal::InvalidTtl)
    );
    assert_eq!(
        leases.acquire(&doc, &worker_a, u64::MAX, 1).await,
        Err(LeaseRefusal::InvalidTtl)
    );

    let grant_a = leases.acquire(&doc, &worker_a, 1_000, 5_000).await.unwrap();
    assert_eq!(grant_a.doc(), &doc);
    assert_eq!(grant_a.owner(), &worker_a);
    assert_eq!(grant_a.epoch(), LeaseEpoch::FIRST);
    assert_eq!(grant_a.expires_at_ms(), 6_000);

    leases
        .verify(&doc, &worker_a, grant_a.epoch(), 5_999)
        .await
        .unwrap();
    assert_eq!(
        leases.verify(&doc, &worker_a, grant_a.epoch(), 6_000).await,
        Err(LeaseRefusal::Fenced)
    );

    assert_eq!(
        leases.acquire(&doc, &worker_b, 2_000, 5_000).await,
        Err(LeaseRefusal::HeldByOther {
            owner: worker_a.clone(),
            expires_at_ms: 6_000,
        })
    );

    let renewed = leases
        .renew(&doc, &worker_a, grant_a.epoch(), 4_000, 5_000)
        .await
        .unwrap();
    assert_eq!(renewed.epoch(), grant_a.epoch());
    assert_eq!(renewed.expires_at_ms(), 9_000);

    assert_eq!(
        leases
            .renew(&doc, &worker_b, grant_a.epoch(), 4_500, 5_000)
            .await,
        Err(LeaseRefusal::Fenced)
    );

    let grant_b = leases.acquire(&doc, &worker_b, 9_000, 5_000).await.unwrap();
    assert_eq!(grant_b.owner(), &worker_b);
    assert_eq!(grant_b.epoch().get(), grant_a.epoch().get() + 1);
    assert_eq!(grant_b.expires_at_ms(), 14_000);

    assert_eq!(
        leases.verify(&doc, &worker_a, grant_a.epoch(), 9_001).await,
        Err(LeaseRefusal::Fenced)
    );
    assert_eq!(
        leases
            .renew(&doc, &worker_a, grant_a.epoch(), 9_001, 5_000)
            .await,
        Err(LeaseRefusal::Fenced)
    );
    assert_eq!(
        leases.release(&doc, &worker_a, grant_a.epoch()).await,
        Err(LeaseRefusal::Fenced)
    );

    leases
        .release(&doc, &worker_b, grant_b.epoch())
        .await
        .unwrap();
    assert_eq!(
        leases.release(&doc, &worker_b, grant_b.epoch()).await,
        Err(LeaseRefusal::Fenced)
    );
    assert_eq!(
        leases.verify(&doc, &worker_b, grant_b.epoch(), 9_002).await,
        Err(LeaseRefusal::Fenced)
    );

    let grant_a2 = leases.acquire(&doc, &worker_a, 9_003, 5_000).await.unwrap();
    assert_eq!(grant_a2.owner(), &worker_a);
    assert_eq!(grant_a2.epoch().get(), grant_b.epoch().get() + 1);
}

#[test]
fn worker_id_validates_invariants() {
    assert_eq!(WorkerId::new(""), Err(WorkerIdError::Empty));
    assert_eq!(WorkerId::new("   "), Err(WorkerIdError::Empty));
    assert_eq!(WorkerId::new("pod\n1"), Err(WorkerIdError::ControlChar));
    let long = "a".repeat(MAX_WORKER_ID_BYTES + 1);
    assert_eq!(
        WorkerId::new(&long),
        Err(WorkerIdError::TooLong {
            len: MAX_WORKER_ID_BYTES + 1,
            max: MAX_WORKER_ID_BYTES,
        })
    );
    assert_eq!(WorkerId::new("  pod-01  ").unwrap().as_str(), "pod-01");
}

#[tokio::test]
async fn memory_doc_leases_satisfies_contract() {
    let leases = MemoryDocLeases::new();
    assert_doc_leases_contract(&leases, "mem").await;
}

#[tokio::test]
async fn sqlite_doc_leases_satisfies_contract() {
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
    let leases = SqlDocLog::new(store, Arc::new(OsDraws));
    assert_doc_leases_contract(&leases, "sqlite").await;

    let dropped_doc = DocId::new("sqlite-dropped-doc");
    let worker = WorkerId::new("worker-drop").unwrap();
    let first = leases
        .acquire(&dropped_doc, &worker, 1_000, 5_000)
        .await
        .unwrap();
    assert_eq!(first.epoch(), LeaseEpoch::FIRST);
    DocLog::drop_doc(&leases, &dropped_doc).await.unwrap();
    assert_eq!(
        leases
            .verify(&dropped_doc, &worker, first.epoch(), 2_000)
            .await,
        Err(LeaseRefusal::Fenced)
    );
    let second = leases
        .acquire(&dropped_doc, &worker, 2_000, 5_000)
        .await
        .unwrap();
    assert_eq!(second.epoch().get(), first.epoch().get() + 1);
    assert_eq!(
        leases
            .verify(&dropped_doc, &worker, first.epoch(), 2_001)
            .await,
        Err(LeaseRefusal::Fenced)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn postgres_doc_leases_satisfies_contract_and_prevents_split_brain() {
    let Ok(url) = std::env::var("NESSA_POSTGRES_URL") else {
        return;
    };
    let namespace = format!(
        "doc_leases_{}",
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
    let leases = Arc::new(SqlDocLog::new(store, Arc::new(OsDraws)));
    assert_doc_leases_contract(leases.as_ref(), "pg").await;

    let raced_doc = DocId::new("pg-raced-doc");
    let mut handles = Vec::new();
    for idx in 0..8 {
        let leases = leases.clone();
        let doc = raced_doc.clone();
        handles.push(tokio::spawn(async move {
            let worker = WorkerId::new(format!("pod-{idx}")).unwrap();
            leases.acquire(&doc, &worker, 10_000, 30_000).await
        }));
    }
    let mut winners = 0usize;
    let mut held = 0usize;
    for handle in handles {
        match handle.await.unwrap() {
            Ok(grant) => {
                assert_eq!(grant.epoch(), LeaseEpoch::FIRST);
                winners += 1;
            }
            Err(LeaseRefusal::HeldByOther { .. }) => held += 1,
            Err(other) => panic!("unexpected lease race error: {other:?}"),
        }
    }
    assert_eq!(winners, 1);
    assert_eq!(held, 7);
}

#[tokio::test]
async fn sql_doc_log_lease_guard_enforces_active_lease() {
    use nessa_docs::{
        application::{DocLogError, LogEntry},
        stand_ins::ManualClock,
    };

    let dir = tempfile::tempdir().unwrap();
    let db_dir = dir.path().join("db");
    std::fs::create_dir(&db_dir).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&db_dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    let store = SqlStore::sqlite(
        &db_dir.join("lease-guard.sqlite3"),
        SCHEMA,
        Epoch::new(1).unwrap(),
    )
    .unwrap();
    let clock = Arc::new(ManualClock::default());
    clock.advance(1_000);
    let worker = WorkerId::new("pod-a").unwrap();
    let log = SqlDocLog::new(store, Arc::new(OsDraws)).with_lease_guard(worker.clone(), clock.clone());

    let doc = DocId::new("guarded-doc");
    let claimed = DocLog::claim(&log, &doc).await.unwrap();

    let entry = |head: u64| LogEntry {
        head,
        change: Some(vec![1, 2, 3]),
        author: None,
        request: None,
        answer: None,
        thread: None,
        at_ms: 1_000,
        owes: Vec::new(),
        version: None,
    };

    // Without an active lease in doc_leases, write must be fenced as Superseded.
    assert_eq!(
        DocLog::write(&log, &doc, claimed.session, entry(1)).await,
        Err(DocLogError::Superseded)
    );

    // Acquire lease -> write succeeds.
    log.acquire(&doc, &worker, 1_000, 5_000).await.unwrap();
    DocLog::write(&log, &doc, claimed.session, entry(1))
        .await
        .unwrap();

    // Advance clock past lease expiry -> write is fenced again.
    clock.advance(6_000);
    assert_eq!(
        DocLog::write(&log, &doc, claimed.session, entry(2)).await,
        Err(DocLogError::Superseded)
    );
}

#[tokio::test]
async fn live_docs_wires_cell_worker_and_checkpoints() {
    use async_trait::async_trait;
    use nessa_auth_ports::domain::{AppNamespace, OrganizationId};
    use nessa_docs::{
        application::{
            AccessAsk, CellWorker, DocAccess, DocCheckpoints, DocPorts, DocVersions, LiveDocs,
            NewText, NewVersion, NewestVersion, Save, VersionRefusal, VersionsLeft,
        },
        domain::{
            Author, AuthorKind, Caller, CheckpointPolicy, PersonId, Request, RequestId, ThreadId,
        },
        infrastructure::YrsMerge,
        stand_ins::{ManualClock, MemoryDocCheckpoints, MemoryDocLeases, MemoryDocLog},
    };

    struct OpenAccess;
    #[async_trait]
    impl DocAccess for OpenAccess {
        async fn may(&self, _: &DocId, _: &Caller, _: AccessAsk) -> Option<bool> {
            Some(true)
        }
    }

    struct StaticVersions;
    #[async_trait]
    impl DocVersions for StaticVersions {
        async fn newest(&self, _: &DocId) -> Result<NewestVersion, VersionRefusal> {
            Ok(NewestVersion {
                version: 1,
                text: "hello\n".into(),
            })
        }
        async fn left(&self, _: &DocId) -> Result<VersionsLeft, VersionRefusal> {
            Ok(VersionsLeft {
                versions: 100,
                bytes: 1_000_000,
            })
        }
        async fn has_thread(&self, _: &DocId, _: &ThreadId) -> Result<bool, VersionRefusal> {
            Ok(true)
        }
        async fn record(&self, _: &DocId, _: NewVersion) -> Result<u32, VersionRefusal> {
            Ok(2)
        }
    }

    let clock = Arc::new(ManualClock::default());
    clock.advance(10_000);
    let leases = Arc::new(MemoryDocLeases::new());
    let worker = Arc::new(
        CellWorker::new(
            WorkerId::new("pod-0").unwrap(),
            0,
            1,
            30_000,
            leases.clone(),
            clock.clone(),
        )
        .unwrap(),
    );
    let checkpoints = Arc::new(MemoryDocCheckpoints::default());
    let docs = LiveDocs::new(DocPorts {
        merge: Arc::new(YrsMerge),
        log: Arc::new(MemoryDocLog::default()),
        versions: Arc::new(StaticVersions),
        access: Arc::new(OpenAccess),
        clock,
        document_bytes: 64 * 1024,
    })
    .with_cell_worker(worker.clone())
    .with_checkpoints(checkpoints.clone(), CheckpointPolicy::new(1, 2).unwrap());

    let doc = DocId::new("doc-wired");
    let person = PersonId::new("alice");
    let caller = Caller {
        author: Author {
            kind: AuthorKind::Person,
            person: person.clone(),
            surface: "desktop".into(),
        },
        organization: OrganizationId::new("org-1").unwrap(),
        app: AppNamespace::DEFAULT,
    };

    assert_eq!(worker.held_count(), 0);
    let _joined = docs.join(&doc, caller.clone(), None).await.unwrap();
    assert_eq!(worker.held_count(), 1);

    let save = Save {
        author: caller.author,
        request: Request {
            id: RequestId::new("req-1"),
            ask: "edit-1".into(),
        },
        new: NewText::Whole {
            base: 1,
            text: "hello world\n".into(),
        },
        thread: None,
    };
    let _ = docs.take(&doc, &save).await.unwrap();
    let seqs = checkpoints.list_checkpoints(&doc).await.unwrap();
    assert!(!seqs.is_empty(), "checkpoint must be written after edit");
}
