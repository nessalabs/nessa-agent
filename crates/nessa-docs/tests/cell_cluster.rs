use async_trait::async_trait;
use nessa_data::{BlockingDatabase, Epoch, PoolOptions, PostgresTarget, SqlStore};
use nessa_docs::{
    application::{CellCluster, CellRouteError, CellWorker, DocLeases},
    domain::{DocId, DocLeaseGrant, LeaseEpoch, LeaseRefusal, WorkerId},
    infrastructure::{OsDraws, SqlDocLog, SCHEMA},
    stand_ins::{ManualClock, MemoryDocLeases},
};
use nessa_docs_core::shard_ring::CellRouter;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use tokio::sync::Notify;

async fn assert_multi_cell_routing_and_failover(
    leases_cell_a: Arc<dyn DocLeases>,
    leases_cell_ent: Arc<dyn DocLeases>,
    prefix: &str,
) {
    let clock = Arc::new(ManualClock::default());
    let router = CellRouter::new(vec!["cell-shared-1".into()])
        .with_dedicated("org-enterprise-acme", "cell-ent-acme");
    let mut cluster = CellCluster::new(router);

    let shared_workers: Vec<Arc<CellWorker>> = (0..4)
        .map(|shard| {
            Arc::new(
                CellWorker::new(
                    WorkerId::new(format!("{prefix}-shared-pod-{shard}")).unwrap(),
                    shard,
                    4,
                    10_000,
                    leases_cell_a.clone(),
                    clock.clone(),
                )
                .unwrap(),
            )
        })
        .collect();
    let ent_workers: Vec<Arc<CellWorker>> = (0..2)
        .map(|shard| {
            Arc::new(
                CellWorker::new(
                    WorkerId::new(format!("{prefix}-ent-pod-{shard}")).unwrap(),
                    shard,
                    2,
                    10_000,
                    leases_cell_ent.clone(),
                    clock.clone(),
                )
                .unwrap(),
            )
        })
        .collect();

    cluster.add_cell("cell-shared-1", shared_workers.clone());
    cluster.add_cell("cell-ent-acme", ent_workers.clone());

    let doc = DocId::new(format!("{prefix}-doc-alpha"));
    let (owner, grant1) = cluster.claim_for_org("org-startup-1", &doc).await.unwrap();
    assert!(owner.worker_id().as_str().contains("shared-pod-"));
    assert_eq!(owner.verify_held(&doc).await.unwrap(), grant1.epoch());

    let wrong_shard = (owner.shard_index() + 1) % 4;
    let wrong_worker = &shared_workers[wrong_shard as usize];
    assert_eq!(
        wrong_worker.claim_room(&doc).await,
        Err(CellRouteError::RedirectShard {
            expected: owner.shard_index(),
            actual: wrong_shard,
        })
    );
    assert!(matches!(
        wrong_worker.claim_room_failover(&doc).await,
        Err(CellRouteError::HeldByOther { .. })
    ));

    clock.advance(5_000);
    let (renewed, evicted) = owner.renew_all().await;
    assert_eq!(renewed, 1);
    assert!(evicted.is_empty());

    clock.advance(15_000);
    let grant2 = wrong_worker.claim_room_failover(&doc).await.unwrap();
    assert_eq!(grant2.epoch().get(), grant1.epoch().get() + 1);

    assert_eq!(
        owner.verify_held(&doc).await,
        Err(CellRouteError::Lease(LeaseRefusal::Fenced))
    );
    assert_eq!(owner.held_count(), 0);

    let released = wrong_worker.drain().await;
    assert_eq!(released, 1);
    assert_eq!(wrong_worker.held_count(), 0);

    let ent_doc = DocId::new(format!("{prefix}-doc-acme"));
    let (ent_owner, _) = cluster
        .claim_for_org("org-enterprise-acme", &ent_doc)
        .await
        .unwrap();
    assert!(ent_owner.worker_id().as_str().contains("ent-pod-"));
}

#[tokio::test]
async fn memory_cell_cluster_routes_fences_and_fails_over() {
    assert_multi_cell_routing_and_failover(
        Arc::new(MemoryDocLeases::new()),
        Arc::new(MemoryDocLeases::new()),
        "mem",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn postgres_cell_cluster_routes_fences_and_fails_over() {
    let Ok(url) = std::env::var("NESSA_POSTGRES_URL") else {
        return;
    };
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let (store_a, store_b) = tokio::task::spawn_blocking(move || {
        let db = BlockingDatabase::open(&url, PoolOptions::default()).unwrap();
        let a = SqlStore::postgres(
            &PostgresTarget {
                database: db.clone(),
                schema: format!("cell_a_{stamp}"),
            },
            SCHEMA,
            Epoch::new(1).unwrap(),
        )
        .unwrap();
        let b = SqlStore::postgres(
            &PostgresTarget {
                database: db,
                schema: format!("cell_b_{stamp}"),
            },
            SCHEMA,
            Epoch::new(1).unwrap(),
        )
        .unwrap();
        (a, b)
    })
    .await
    .unwrap();
    let leases_a = Arc::new(SqlDocLog::new(store_a, Arc::new(OsDraws)));
    let leases_b = Arc::new(SqlDocLog::new(store_b, Arc::new(OsDraws)));
    assert_multi_cell_routing_and_failover(leases_a, leases_b, "pg").await;
}

struct ControlledLeases {
    inner: MemoryDocLeases,
    acquire_entered: Arc<Notify>,
    acquire_release: Arc<Notify>,
    block_acquire: AtomicBool,
    fail_release: AtomicBool,
}

#[async_trait]
impl DocLeases for ControlledLeases {
    async fn acquire(
        &self,
        doc: &DocId,
        worker: &WorkerId,
        now_ms: u64,
        ttl_ms: u64,
    ) -> Result<DocLeaseGrant, LeaseRefusal> {
        if self.block_acquire.swap(false, Ordering::SeqCst) {
            self.acquire_entered.notify_one();
            self.acquire_release.notified().await;
        }
        self.inner.acquire(doc, worker, now_ms, ttl_ms).await
    }

    async fn renew(
        &self,
        doc: &DocId,
        worker: &WorkerId,
        epoch: LeaseEpoch,
        now_ms: u64,
        ttl_ms: u64,
    ) -> Result<DocLeaseGrant, LeaseRefusal> {
        self.inner.renew(doc, worker, epoch, now_ms, ttl_ms).await
    }

    async fn verify(
        &self,
        doc: &DocId,
        worker: &WorkerId,
        epoch: LeaseEpoch,
        now_ms: u64,
    ) -> Result<(), LeaseRefusal> {
        self.inner.verify(doc, worker, epoch, now_ms).await
    }

    async fn release(
        &self,
        doc: &DocId,
        worker: &WorkerId,
        epoch: LeaseEpoch,
    ) -> Result<(), LeaseRefusal> {
        if self.fail_release.load(Ordering::SeqCst) {
            return Err(LeaseRefusal::Unavailable("simulated outage".into()));
        }
        self.inner.release(doc, worker, epoch).await
    }
}

#[tokio::test]
async fn concurrent_claims_serialize_without_bumping_epoch() {
    let clock = Arc::new(ManualClock::default());
    let leases = Arc::new(MemoryDocLeases::default());
    let worker = Arc::new(
        CellWorker::new(
            WorkerId::new("pod-serial").unwrap(),
            0,
            1,
            10_000,
            leases,
            clock,
        )
        .unwrap(),
    );
    let doc = DocId::new("doc-serial");
    let mut handles = Vec::new();
    for _ in 0..8 {
        let w = worker.clone();
        let d = doc.clone();
        handles.push(tokio::spawn(async move { w.claim_room(&d).await.unwrap() }));
    }
    for handle in handles {
        let grant = handle.await.unwrap();
        assert_eq!(grant.epoch().get(), 1);
    }
    assert_eq!(worker.verify_held(&doc).await.unwrap().get(), 1);
}

#[tokio::test]
async fn drain_waits_for_in_flight_claim_blocks_new_claims_and_retries_unavailable_release() {
    let clock = Arc::new(ManualClock::default());
    let entered = Arc::new(Notify::new());
    let release = Arc::new(Notify::new());
    let leases = Arc::new(ControlledLeases {
        inner: MemoryDocLeases::default(),
        acquire_entered: entered.clone(),
        acquire_release: release.clone(),
        block_acquire: AtomicBool::new(true),
        fail_release: AtomicBool::new(true),
    });
    let worker = Arc::new(
        CellWorker::new(
            WorkerId::new("pod-drain").unwrap(),
            0,
            1,
            10_000,
            leases.clone(),
            clock,
        )
        .unwrap(),
    );
    let doc = DocId::new("doc-drain-race");
    let w_claim = worker.clone();
    let d_claim = doc.clone();
    let claim_task = tokio::spawn(async move { w_claim.claim_room(&d_claim).await });
    entered.notified().await;

    let w_drain = worker.clone();
    let drain_task = tokio::spawn(async move { w_drain.drain().await });
    tokio::task::yield_now().await;
    release.notify_one();

    let grant = claim_task.await.unwrap().unwrap();
    assert_eq!(grant.epoch().get(), 1);
    let released_first = drain_task.await.unwrap();
    assert_eq!(released_first, 0);
    assert_eq!(worker.held_count(), 1);

    assert_eq!(worker.claim_room(&doc).await, Err(CellRouteError::Draining));

    leases.fail_release.store(false, Ordering::SeqCst);
    let released_retry = worker.drain().await;
    assert_eq!(released_retry, 1);
    assert_eq!(worker.held_count(), 0);
}
