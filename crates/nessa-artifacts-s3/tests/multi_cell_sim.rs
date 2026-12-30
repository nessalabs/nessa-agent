use async_trait::async_trait;
use nessa_artifacts_s3::S3DocCheckpoints;
use nessa_auth_ports::domain::{AppNamespace, OrganizationId, PrincipalId};
use nessa_aws::{s3::S3Bucket, AwsKeys, SecretValue, StaticKeys};
use nessa_data::{Epoch, PostgresTarget, SqlStore};
use nessa_docs::{
    application::{
        compact_and_prune, AccessAsk, CellCluster, CellWorker, DocAccess, DocCheckpoints,
        DocLeases, DocLog, DocMerge, DocPorts, LiveDocs,
    },
    domain::{Caller, CheckpointPolicy, CheckpointRecord, DocId, WorkerId, WriterId},
    infrastructure::{LocalDocCheckpoints, OsDraws, SqlDocLog, YrsMerge, SCHEMA as DOCS_SCHEMA},
    stand_ins::{MemoryDocLeases, MemoryDocLog, MemoryVersions},
};
use nessa_docs_core::{
    binary_sync::{SyncFrame, SyncMessage},
    edits::Splice,
    shard_ring::CellRouter,
};
use nessa_gateway_cloud::live_docs::{BinarySyncSession, DocOwner};
use nessa_postgres::{BlockingDatabase, PoolOptions};
use nessa_timer::WallClock;
use std::{
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use tempfile::tempdir;
use tokio::sync::{Barrier, Semaphore};

struct AllowAll;

#[async_trait]
impl DocAccess for AllowAll {
    async fn may(&self, _: &DocId, _: &Caller, _: AccessAsk) -> Option<bool> {
        Some(true)
    }
}

struct MonotonicClock(AtomicU64);

impl MonotonicClock {
    fn new(start: u64) -> Self {
        Self(AtomicU64::new(start))
    }
}

impl WallClock for MonotonicClock {
    fn now_ms(&self) -> u64 {
        self.0.fetch_add(1, Ordering::Relaxed)
    }
}

fn percentile(sorted: &[u128], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)] as f64 / 1000.0
}

fn report(label: &str, ops: usize, elapsed: Duration, mut micros: Vec<u128>) {
    micros.sort_unstable();
    let rps = ops as f64 / elapsed.as_secs_f64();
    eprintln!(
        "[LOAD] {label}: {ops} ops in {:.2}s ({:.1} ops/s) | p50={:.2}ms p95={:.2}ms p99={:.2}ms max={:.2}ms",
        elapsed.as_secs_f64(),
        rps,
        percentile(&micros, 0.50),
        percentile(&micros, 0.95),
        percentile(&micros, 0.99),
        percentile(&micros, 1.0),
    );
}

fn floci_bucket(endpoint: &str, name: &str) -> Arc<S3Bucket> {
    let creds = Arc::new(StaticKeys(AwsKeys {
        access_key: "test".into(),
        secret_key: SecretValue::new("test"),
        session_token: None,
        expires_at_ms: None,
    }));
    Arc::new(
        S3Bucket::new(
            name,
            "us-east-1",
            Some(endpoint),
            creds,
            Duration::from_secs(15),
        )
        .unwrap(),
    )
}

#[derive(Clone, Copy)]
struct SimScale {
    orgs: usize,
    docs_per_cell_test: usize,
    binary_rooms: usize,
    editors_per_room: usize,
    edits_per_editor: usize,
    checkpoint_docs: usize,
    edits_per_checkpoint_doc: u64,
}

async fn run_multi_cell_workload(
    label_prefix: &str,
    leases_shared_1: Arc<dyn DocLeases>,
    leases_shared_2: Arc<dyn DocLeases>,
    leases_ent: Arc<dyn DocLeases>,
    scale: SimScale,
) {
    let clock = Arc::new(MonotonicClock::new(10_000));
    let router = CellRouter::new(vec!["cell-shared-1".into(), "cell-shared-2".into()])
        .with_dedicated("org-enterprise-0", "cell-ent-0");
    let mut cluster = CellCluster::new(router);

    let cell_defs: [(&str, Arc<dyn DocLeases>); 3] = [
        ("cell-shared-1", leases_shared_1),
        ("cell-shared-2", leases_shared_2),
        ("cell-ent-0", leases_ent),
    ];
    let mut pod_lists = Vec::new();
    for (cell_name, leases) in cell_defs {
        let workers: Vec<Arc<CellWorker>> = (0..4)
            .map(|shard| {
                Arc::new(
                    CellWorker::new(
                        WorkerId::new(format!("{label_prefix}-{cell_name}-pod-{shard}")).unwrap(),
                        shard,
                        4,
                        30_000,
                        leases.clone(),
                        clock.clone(),
                    )
                    .unwrap(),
                )
            })
            .collect();
        pod_lists.push((cell_name, workers.clone()));
        cluster.add_cell(cell_name, workers);
    }
    let cluster = Arc::new(cluster);

    let sem = Arc::new(Semaphore::new(32));
    let started = Instant::now();
    let mut handles = Vec::with_capacity(scale.docs_per_cell_test);
    for idx in 0..scale.docs_per_cell_test {
        let cluster = cluster.clone();
        let sem = sem.clone();
        let org = if idx % 10 == 0 {
            "org-enterprise-0".to_owned()
        } else {
            format!("org-shared-{}", idx % scale.orgs.max(1))
        };
        let doc = DocId::new(format!("{label_prefix}-cell-doc-{idx}"));
        handles.push(tokio::spawn(async move {
            let _permit = sem.acquire_owned().await.unwrap();
            let t0 = Instant::now();
            let (worker, grant) = cluster.claim_for_org(&org, &doc).await.unwrap();
            assert!(grant.epoch().get() >= 1);
            let verified = worker.verify_held(&doc).await.unwrap();
            assert_eq!(verified, grant.epoch());
            t0.elapsed().as_micros()
        }));
    }
    let mut micros = Vec::with_capacity(handles.len());
    for handle in handles {
        micros.push(handle.await.unwrap());
    }
    let total_ops = micros.len() * 2;
    report(
        &format!("{label_prefix} W5 12-pod multi-cell claim+verify"),
        total_ops,
        started.elapsed(),
        micros,
    );

    let failover_start = Instant::now();
    let doomed_pod = &pod_lists[0].1[0];
    let backup_pod = &pod_lists[0].1[1];
    let drained_count = doomed_pod.drain().await;
    let mut failover_micros = Vec::new();
    for idx in 0..scale.docs_per_cell_test {
        if idx % 10 == 0 {
            continue;
        }
        let org = format!("org-shared-{}", idx % scale.orgs.max(1));
        let doc = DocId::new(format!("{label_prefix}-cell-doc-{idx}"));
        let routed = cluster.route_worker(&org, &doc).unwrap();
        if routed.worker_id() == doomed_pod.worker_id() {
            let t0 = Instant::now();
            let grant = backup_pod.claim_room_failover(&doc).await.unwrap();
            assert!(grant.epoch().get() >= 2);
            failover_micros.push(t0.elapsed().as_micros());
        }
    }
    assert_eq!(failover_micros.len(), drained_count);
    if !failover_micros.is_empty() {
        report(
            &format!("{label_prefix} W5 live pod drain+failover takeover"),
            failover_micros.len(),
            failover_start.elapsed(),
            failover_micros,
        );
    }
}

async fn run_binary_sync_workload(label_prefix: &str, log: Arc<dyn DocLog>, scale: SimScale) {
    let versions = Arc::new(MemoryVersions::new(200));
    for room in 0..scale.binary_rooms {
        versions.publish(
            &DocId::new(format!("{label_prefix}-bin-room-{room}")),
            "# Shared Live Document\n",
        );
    }
    let docs = Arc::new(LiveDocs::new(DocPorts {
        merge: Arc::new(YrsMerge),
        log,
        versions,
        access: Arc::new(AllowAll),
        clock: Arc::new(MonotonicClock::new(100_000)),
        document_bytes: 8 * 1024 * 1024,
    }));

    let org = OrganizationId::new("org-sim").unwrap();
    let app = AppNamespace::parse("desktop").unwrap();
    let total_editors = scale.binary_rooms * scale.editors_per_room;
    let join_barrier = Arc::new(Barrier::new(total_editors));
    let done_barrier = Arc::new(Barrier::new(total_editors));
    let mut handles = Vec::with_capacity(total_editors);

    for room in 0..scale.binary_rooms {
        let doc_id = format!("{label_prefix}-bin-room-{room}");
        for editor in 0..scale.editors_per_room {
            let docs = docs.clone();
            let join_barrier = join_barrier.clone();
            let done_barrier = done_barrier.clone();
            let org = org.clone();
            let app = app.clone();
            let doc_id = doc_id.clone();
            handles.push(tokio::spawn(async move {
                let owner = DocOwner {
                    organization: org,
                    principal: PrincipalId::new(format!("user-r{room}-e{editor}")).unwrap(),
                    app,
                    surface: "desktop".into(),
                };
                let (session, mut rx) = BinarySyncSession::connect(docs, owner);
                let drain = tokio::spawn(async move { while rx.recv().await.is_some() {} });

                let join_frame = SyncFrame::new(
                    doc_id.as_str(),
                    SyncMessage::sync_step_1(Vec::new()).unwrap(),
                )
                .unwrap()
                .encode();
                let reply = session.handle_bytes(&join_frame).await.unwrap();
                assert!(reply.is_some());

                let writer = session.writer_for(&doc_id).unwrap();
                let merge = YrsMerge;
                let mut local_doc = merge.open(writer).unwrap();

                join_barrier.wait().await;
                let burst_start = Instant::now();

                let mut local_micros = Vec::with_capacity(scale.edits_per_editor + 1);
                let t_aware = Instant::now();
                let aware_frame = SyncFrame::new(
                    doc_id.as_str(),
                    SyncMessage::awareness(0, format!(r#"{{"cursor":{editor}}}"#).into_bytes())
                        .unwrap(),
                )
                .unwrap()
                .encode();
                session.handle_bytes(&aware_frame).await.unwrap();
                local_micros.push(t_aware.elapsed().as_micros());

                for step in 0..scale.edits_per_editor {
                    let pos = local_doc.text().len();
                    let delta = local_doc
                        .splice(&[Splice {
                            at: pos,
                            delete: 0,
                            insert: format!("r{room}e{editor}s{step}\n"),
                        }])
                        .unwrap()
                        .unwrap();
                    let t_upd = Instant::now();
                    let update_frame =
                        SyncFrame::new(doc_id.as_str(), SyncMessage::update(0, delta).unwrap())
                            .unwrap()
                            .encode();
                    let ack = session.handle_bytes(&update_frame).await.unwrap();
                    assert!(ack.is_some());
                    local_micros.push(t_upd.elapsed().as_micros());
                }

                let burst_elapsed = burst_start.elapsed();
                done_barrier.wait().await;
                session.close().await;
                drop(session);
                let _ = drain.await;
                (local_micros, burst_elapsed)
            }));
        }
    }

    let mut all_micros = Vec::new();
    let mut max_burst = Duration::ZERO;
    for handle in handles {
        let (micros, elapsed) = handle.await.unwrap();
        all_micros.extend(micros);
        if elapsed > max_burst {
            max_burst = elapsed;
        }
    }
    report(
        &format!(
            "{label_prefix} W6 binary Yjs sync ({} rooms x {} editors = {} simultaneously connected)",
            scale.binary_rooms, scale.editors_per_room, total_editors
        ),
        all_micros.len(),
        max_burst,
        all_micros,
    );
}

async fn run_checkpoint_compaction_workload(
    label_prefix: &str,
    checkpoints: Arc<dyn DocCheckpoints>,
    scale: SimScale,
) {
    let policy = CheckpointPolicy::new(25, 5).unwrap();
    let sem = Arc::new(Semaphore::new(16));
    let started = Instant::now();
    let mut handles = Vec::with_capacity(scale.checkpoint_docs);

    for idx in 0..scale.checkpoint_docs {
        let checkpoints = checkpoints.clone();
        let sem = sem.clone();
        let doc = DocId::new(format!("{label_prefix}-ckpt-doc-{idx}"));
        handles.push(tokio::spawn(async move {
            let _permit = sem.acquire_owned().await.unwrap();
            let merge = YrsMerge;
            let mut live = merge.open(WriterId::new(1)).unwrap();
            let mut since = 0usize;
            let mut op_micros = Vec::new();

            for edit in 1u64..=scale.edits_per_checkpoint_doc {
                let pos = live.text().len();
                live.splice(&[Splice {
                    at: pos,
                    delete: 0,
                    insert: format!("d{idx}-edit-{edit:03}\n"),
                }])
                .unwrap();
                since += 1;
                if policy.should_checkpoint(since) || edit == scale.edits_per_checkpoint_doc {
                    let record = CheckpointRecord::new(edit, live.lacking(None).unwrap()).unwrap();
                    let t0 = Instant::now();
                    compact_and_prune(checkpoints.as_ref(), &doc, &record, policy)
                        .await
                        .unwrap();
                    op_micros.push(t0.elapsed().as_micros());
                    since = 0;
                }
            }

            let kept = checkpoints.list_checkpoints(&doc).await.unwrap();
            assert!(kept.len() <= policy.keep_last());
            let t_recover = Instant::now();
            let latest = checkpoints.latest_checkpoint(&doc).await.unwrap().unwrap();
            let mut recovered = merge.open(WriterId::new(2)).unwrap();
            recovered.merge(latest.bytes()).unwrap();
            assert_eq!(recovered.text(), live.text());
            op_micros.push(t_recover.elapsed().as_micros());
            op_micros
        }));
    }

    let mut all_micros = Vec::new();
    for handle in handles {
        all_micros.extend(handle.await.unwrap());
    }
    report(
        &format!(
            "{label_prefix} W7 checkpoint compact+prune+recover ({} docs x {} edits)",
            scale.checkpoint_docs, scale.edits_per_checkpoint_doc
        ),
        all_micros.len(),
        started.elapsed(),
        all_micros,
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn multi_cell_sim_smoke_local() {
    let scale = SimScale {
        orgs: 10,
        docs_per_cell_test: 24,
        binary_rooms: 4,
        editors_per_room: 3,
        edits_per_editor: 3,
        checkpoint_docs: 2,
        edits_per_checkpoint_doc: 60,
    };
    run_multi_cell_workload(
        "smoke",
        Arc::new(MemoryDocLeases::default()),
        Arc::new(MemoryDocLeases::default()),
        Arc::new(MemoryDocLeases::default()),
        scale,
    )
    .await;
    run_binary_sync_workload("smoke", Arc::new(MemoryDocLog::default()), scale).await;
    let dir = tempdir().unwrap();
    run_checkpoint_compaction_workload(
        "smoke",
        Arc::new(LocalDocCheckpoints::new(dir.path())),
        scale,
    )
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn local_multi_cell_traffic_simulation() {
    if std::env::var("NESSA_LOAD_SIM").as_deref() != Ok("1") {
        return;
    }
    let scale = SimScale {
        orgs: 100,
        docs_per_cell_test: 200,
        binary_rooms: 50,
        editors_per_room: 10,
        edits_per_editor: 5,
        checkpoint_docs: 10,
        edits_per_checkpoint_doc: 260,
    };
    run_multi_cell_workload(
        "local",
        Arc::new(MemoryDocLeases::default()),
        Arc::new(MemoryDocLeases::default()),
        Arc::new(MemoryDocLeases::default()),
        scale,
    )
    .await;
    run_binary_sync_workload("local", Arc::new(MemoryDocLog::default()), scale).await;
    let dir = tempdir().unwrap();
    run_checkpoint_compaction_workload(
        "local",
        Arc::new(LocalDocCheckpoints::new(dir.path())),
        scale,
    )
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn cloud_pg_floci_multi_cell_traffic_simulation() {
    if std::env::var("NESSA_LOAD_SIM").as_deref() != Ok("1") {
        return;
    }
    let (Ok(endpoint), Ok(pg_url)) = (
        std::env::var("NESSA_FLOCI_ENDPOINT"),
        std::env::var("NESSA_POSTGRES_URL"),
    ) else {
        return;
    };

    let pid = std::process::id();
    let (store_s1, store_s2, store_ent, store_bin) = tokio::task::spawn_blocking(move || {
        let db = BlockingDatabase::open(&pg_url, PoolOptions::default()).unwrap();
        let open_schema = |schema: String| {
            let target = PostgresTarget {
                database: db.clone(),
                schema,
            };
            SqlStore::postgres(&target, DOCS_SCHEMA, Epoch::new(1).unwrap()).unwrap()
        };
        (
            open_schema(format!("sim_cell_s1_{pid}")),
            open_schema(format!("sim_cell_s2_{pid}")),
            open_schema(format!("sim_cell_ent_{pid}")),
            open_schema(format!("sim_bin_log_{pid}")),
        )
    })
    .await
    .unwrap();

    let bucket_name = format!("nessa-sim-ckpt-{pid}");
    let bucket = floci_bucket(&endpoint, &bucket_name);
    bucket.create_bucket().await.unwrap();

    let scale = SimScale {
        orgs: 100,
        docs_per_cell_test: 200,
        binary_rooms: 50,
        editors_per_room: 10,
        edits_per_editor: 5,
        checkpoint_docs: 10,
        edits_per_checkpoint_doc: 260,
    };

    run_multi_cell_workload(
        "cloud-pg16",
        Arc::new(SqlDocLog::new(store_s1, Arc::new(OsDraws))),
        Arc::new(SqlDocLog::new(store_s2, Arc::new(OsDraws))),
        Arc::new(SqlDocLog::new(store_ent, Arc::new(OsDraws))),
        scale,
    )
    .await;

    run_binary_sync_workload(
        "cloud-pg16",
        Arc::new(SqlDocLog::new(store_bin, Arc::new(OsDraws))),
        scale,
    )
    .await;

    run_checkpoint_compaction_workload(
        "cloud-floci-s3",
        Arc::new(S3DocCheckpoints::new(bucket)),
        scale,
    )
    .await;
}
