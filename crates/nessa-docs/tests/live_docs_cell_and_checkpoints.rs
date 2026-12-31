use async_trait::async_trait;
use nessa_auth_ports::domain::{AppNamespace, OrganizationId};
use nessa_docs::{
    application::{
        AccessAsk, CellRouteError, CellWorker, DocCheckpoints, DocLeases, DocMerge, DocPorts,
        DocVersions, LiveDocs, Piece,
    },
    domain::{
        Author, AuthorKind, Caller, CheckpointPolicy, DocId, DocLeaseGrant, DocRefusal, LeaseEpoch,
        LeaseRefusal, PersonId, WorkerId, WriterId,
    },
    infrastructure::{LocalDocCheckpoints, YrsMerge},
    stand_ins::{
        ManualClock, MemoryAccess, MemoryDocCheckpoints, MemoryDocLeases, MemoryDocLog,
        MemoryVersions,
    },
};
use nessa_docs_core::edits::Splice;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::Duration;
use tempfile::tempdir;

fn caller(person: &str) -> Caller {
    Caller {
        author: Author {
            kind: AuthorKind::Person,
            person: PersonId::new(person),
            surface: "desktop".into(),
        },
        organization: OrganizationId::new("org").unwrap(),
        app: AppNamespace::DEFAULT,
    }
}

fn ports(
    log: Arc<MemoryDocLog>,
    versions: Arc<MemoryVersions>,
    access: Arc<MemoryAccess>,
    clock: Arc<ManualClock>,
) -> DocPorts {
    DocPorts {
        merge: Arc::new(YrsMerge),
        log,
        versions,
        access,
        clock,
        document_bytes: 1024 * 1024,
    }
}

#[tokio::test]
async fn live_docs_cell_worker_claims_fences_and_releases_room_leases() {
    let doc = DocId::new("doc-cell-lease");
    let missing = DocId::new("doc-missing-lease");
    let ana = PersonId::new("ana");
    let log = Arc::new(MemoryDocLog::default());
    let versions = Arc::new(MemoryVersions::new(200));
    versions.publish(&doc, "initial");
    let access = Arc::new(MemoryAccess::default());
    access.allow(&doc, &ana, Some(AccessAsk::Write));
    access.allow(&missing, &ana, Some(AccessAsk::Write));
    let clock = Arc::new(ManualClock::default());
    let leases = Arc::new(MemoryDocLeases::new());

    let worker_a = Arc::new(
        CellWorker::new(
            WorkerId::new("pod-a").unwrap(),
            0,
            1,
            10_000,
            leases.clone(),
            clock.clone(),
        )
        .unwrap(),
    );
    let worker_b = Arc::new(
        CellWorker::new(
            WorkerId::new("pod-b").unwrap(),
            0,
            1,
            10_000,
            leases.clone(),
            clock.clone(),
        )
        .unwrap(),
    );

    let docs_a = Arc::new(
        LiveDocs::new(ports(
            log.clone(),
            versions.clone(),
            access.clone(),
            clock.clone(),
        ))
        .with_cell_worker(worker_a.clone()),
    );
    let docs_b = Arc::new(
        LiveDocs::new(ports(log, versions, access, clock)).with_cell_worker(worker_b.clone()),
    );

    assert_eq!(
        docs_a.join(&missing, caller("ana"), None).await.err(),
        Some(DocRefusal::NotFound)
    );
    assert_eq!(worker_a.held_count(), 0);

    let joined_a = docs_a.join(&doc, caller("ana"), None).await.unwrap();
    assert_eq!(worker_a.held_count(), 1);
    assert!(worker_a.verify_held(&doc).await.is_ok());

    assert_eq!(
        docs_b.join(&doc, caller("ana"), None).await.err(),
        Some(DocRefusal::Unavailable)
    );
    assert_eq!(worker_b.held_count(), 0);
    assert!(matches!(
        worker_b.claim_room(&doc).await,
        Err(CellRouteError::HeldByOther { .. })
    ));

    docs_a.leave(&joined_a.live).await;
    assert_eq!(worker_a.held_count(), 0);

    let joined_b = docs_b.join(&doc, caller("ana"), None).await.unwrap();
    assert_eq!(worker_b.held_count(), 1);
    assert!(worker_b.verify_held(&doc).await.is_ok());

    docs_b.evict_room(&doc).await;
    assert_eq!(worker_b.held_count(), 0);
    assert_eq!(
        docs_b.presence(&joined_b.live, None).await,
        Err(DocRefusal::Ended)
    );
}

#[tokio::test]
async fn live_docs_stale_epoch_eviction_does_not_evict_reopened_room() {
    let doc = DocId::new("doc-stale-evict");
    let ana = PersonId::new("ana");
    let log = Arc::new(MemoryDocLog::default());
    let versions = Arc::new(MemoryVersions::new(200));
    versions.publish(&doc, "initial");
    let access = Arc::new(MemoryAccess::default());
    access.allow(&doc, &ana, Some(AccessAsk::Write));
    let clock = Arc::new(ManualClock::default());
    let leases = Arc::new(MemoryDocLeases::new());

    let worker = Arc::new(
        CellWorker::new(
            WorkerId::new("pod-a").unwrap(),
            0,
            1,
            10_000,
            leases,
            clock.clone(),
        )
        .unwrap(),
    );
    let docs = Arc::new(
        LiveDocs::new(ports(log, versions, access, clock)).with_cell_worker(worker.clone()),
    );

    let first = docs.join(&doc, caller("ana"), None).await.unwrap();
    let epoch1 = worker.verify_held(&doc).await.unwrap();
    docs.leave(&first.live).await;
    assert_eq!(worker.held_count(), 0);

    let second = docs.join(&doc, caller("ana"), None).await.unwrap();
    let epoch2 = worker.verify_held(&doc).await.unwrap();
    assert!(epoch2 > epoch1);

    docs.evict_room_if_epoch(&doc, epoch1).await;
    assert_eq!(worker.held_count(), 1);
    assert_eq!(worker.verify_held(&doc).await, Ok(epoch2));
    assert!(docs.presence(&second.live, None).await.is_ok());

    docs.evict_room_if_epoch(&doc, epoch2).await;
    assert_eq!(worker.held_count(), 0);
    assert_eq!(
        docs.presence(&second.live, None).await,
        Err(DocRefusal::Ended)
    );
}

async fn assert_live_docs_checkpoint_compact_and_recover(
    checkpoints: Arc<dyn DocCheckpoints>,
    doc_name: &str,
) {
    let doc = DocId::new(doc_name);
    let ana = PersonId::new("ana");
    let log = Arc::new(MemoryDocLog::default());
    let versions = Arc::new(MemoryVersions::new(200));
    versions.publish(&doc, "seed");
    let access = Arc::new(MemoryAccess::default());
    access.allow(&doc, &ana, Some(AccessAsk::Write));
    let clock = Arc::new(ManualClock::default());
    let policy = CheckpointPolicy::new(3, 2).unwrap();

    let docs = Arc::new(
        LiveDocs::new(ports(
            log.clone(),
            versions.clone(),
            access.clone(),
            clock.clone(),
        ))
        .with_checkpoints(checkpoints.clone())
        .with_checkpoint_policy(policy),
    );

    let joined = docs.join(&doc, caller("ana"), None).await.unwrap();
    let mut local = YrsMerge.open(joined.live.writer).unwrap();
    local.merge(&joined.change).unwrap();

    for step in 1..=9 {
        let append = format!("-{step}");
        let at = local.text().len();
        let delta = local
            .splice(&[Splice {
                at,
                delete: 0,
                insert: append,
            }])
            .unwrap()
            .unwrap();
        let piece = Piece {
            at: 0,
            data: &delta,
            more: false,
        };
        assert!(docs.change(&joined.live, piece).await.unwrap().is_some());
    }

    let kept = checkpoints.list_checkpoints(&doc).await.unwrap();
    assert_eq!(kept.len(), 2);
    let latest = checkpoints.latest_checkpoint(&doc).await.unwrap().unwrap();
    assert_eq!(Some(latest.seq()), kept.last().copied());

    let mut decoded = YrsMerge.open(WriterId::new(999)).unwrap();
    decoded.merge(latest.bytes()).unwrap();
    let expected = local.text();
    assert_eq!(decoded.text(), expected);

    docs.done(&joined.live).await.unwrap();
    docs.leave(&joined.live).await;
    docs.tick().await;

    let reopened = Arc::new(
        LiveDocs::new(ports(log, versions, access, clock))
            .with_checkpoints(checkpoints)
            .with_checkpoint_policy(policy),
    );
    assert_eq!(reopened.text(&doc).await.unwrap(), expected);
}

#[tokio::test]
async fn live_docs_memory_checkpoints_compact_prune_and_recover() {
    let checkpoints: Arc<dyn DocCheckpoints> = Arc::new(MemoryDocCheckpoints::default());
    assert_live_docs_checkpoint_compact_and_recover(checkpoints, "doc-mem-cp").await;
}

#[tokio::test]
async fn live_docs_local_disk_checkpoints_compact_prune_and_recover() {
    let dir = tempdir().unwrap();
    let checkpoints: Arc<dyn DocCheckpoints> = Arc::new(LocalDocCheckpoints::new(dir.path()));
    assert_live_docs_checkpoint_compact_and_recover(checkpoints, "doc-local-cp").await;
}

struct FlakyReleaseLeases {
    inner: MemoryDocLeases,
    fail_release: AtomicBool,
}

#[async_trait]
impl DocLeases for FlakyReleaseLeases {
    async fn acquire(
        &self,
        doc: &DocId,
        worker: &WorkerId,
        now_ms: u64,
        ttl_ms: u64,
    ) -> Result<DocLeaseGrant, LeaseRefusal> {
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

    async fn release(
        &self,
        doc: &DocId,
        worker: &WorkerId,
        epoch: LeaseEpoch,
    ) -> Result<(), LeaseRefusal> {
        if self.fail_release.load(Ordering::SeqCst) {
            return Err(LeaseRefusal::Unavailable("transient db failure".into()));
        }
        self.inner.release(doc, worker, epoch).await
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
}

#[tokio::test]
async fn live_docs_failed_release_retries_release_instead_of_renewing_abandoned_lease() {
    let doc = DocId::new("doc-flaky-release");
    let ana = PersonId::new("ana");
    let log = Arc::new(MemoryDocLog::default());
    let versions = Arc::new(MemoryVersions::new(200));
    versions.publish(&doc, "initial");
    let access = Arc::new(MemoryAccess::default());
    access.allow(&doc, &ana, Some(AccessAsk::Write));
    let clock = Arc::new(ManualClock::default());
    let leases = Arc::new(FlakyReleaseLeases {
        inner: MemoryDocLeases::new(),
        fail_release: AtomicBool::new(false),
    });

    let worker_a = Arc::new(
        CellWorker::new(
            WorkerId::new("pod-a").unwrap(),
            0,
            1,
            10_000,
            leases.clone(),
            clock.clone(),
        )
        .unwrap(),
    );
    let worker_b = Arc::new(
        CellWorker::new(
            WorkerId::new("pod-b").unwrap(),
            0,
            1,
            10_000,
            leases.clone(),
            clock.clone(),
        )
        .unwrap(),
    );

    let docs_a = Arc::new(
        LiveDocs::new(ports(log, versions, access, clock.clone()))
            .with_cell_worker(worker_a.clone()),
    );

    let joined = docs_a.join(&doc, caller("ana"), None).await.unwrap();
    assert_eq!(worker_a.held_count(), 1);

    leases.fail_release.store(true, Ordering::SeqCst);
    docs_a.leave(&joined.live).await;
    assert_eq!(worker_a.held_count(), 0);
    assert!(matches!(
        worker_b.claim_room(&doc).await,
        Err(CellRouteError::HeldByOther { .. })
    ));

    let (renewed, evicted) = worker_a.renew_all_with_epochs().await;
    assert_eq!(renewed, 0);
    assert!(evicted.is_empty());

    leases.fail_release.store(false, Ordering::SeqCst);
    let (renewed, evicted) = worker_a.renew_all_with_epochs().await;
    assert_eq!(renewed, 0);
    assert!(evicted.is_empty());

    assert!(worker_b.claim_room(&doc).await.is_ok());
}

#[tokio::test(start_paused = true)]
async fn live_docs_evict_room_schedules_unsettled_recovery_for_unversioned_edits() {
    let doc = DocId::new("doc-evict-recover");
    let ana = PersonId::new("ana");
    let log = Arc::new(MemoryDocLog::default());
    let versions = Arc::new(MemoryVersions::new(200));
    versions.publish(&doc, "seed");
    let access = Arc::new(MemoryAccess::default());
    access.allow(&doc, &ana, Some(AccessAsk::Write));
    let clock = Arc::new(ManualClock::default());
    let leases = Arc::new(MemoryDocLeases::new());

    let worker = Arc::new(
        CellWorker::new(
            WorkerId::new("pod-a").unwrap(),
            0,
            1,
            10_000,
            leases,
            clock.clone(),
        )
        .unwrap(),
    );
    let docs = Arc::new(
        LiveDocs::new(ports(log, versions.clone(), access, clock.clone()))
            .with_cell_worker(worker.clone()),
    );

    let joined = docs.join(&doc, caller("ana"), None).await.unwrap();
    let epoch = worker.verify_held(&doc).await.unwrap();
    let mut local = YrsMerge.open(joined.live.writer).unwrap();
    local.merge(&joined.change).unwrap();
    let delta = local
        .splice(&[Splice {
            at: 4,
            delete: 0,
            insert: " saved".into(),
        }])
        .unwrap()
        .unwrap();
    let piece = Piece {
        at: 0,
        data: &delta,
        more: false,
    };
    assert!(docs.change(&joined.live, piece).await.unwrap().is_some());
    assert_eq!(versions.newest(&doc).await.unwrap().text, "seed");

    docs.evict_room_if_epoch(&doc, epoch).await;
    assert_eq!(worker.held_count(), 0);

    nessa_timer::clock::sleep(Duration::from_secs(61)).await;
    clock.advance(61_000);
    docs.tick().await;

    assert_eq!(versions.newest(&doc).await.unwrap().text, "seed saved");
}

struct PausedRenewLeases {
    inner: MemoryDocLeases,
    fail_release: AtomicBool,
    pause_renew: AtomicBool,
    renew_entered: tokio::sync::Notify,
    allow_renew: tokio::sync::Notify,
}

#[async_trait]
impl DocLeases for PausedRenewLeases {
    async fn acquire(
        &self,
        doc: &DocId,
        worker: &WorkerId,
        now_ms: u64,
        ttl_ms: u64,
    ) -> Result<DocLeaseGrant, LeaseRefusal> {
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
        if self.pause_renew.swap(false, Ordering::SeqCst) {
            self.renew_entered.notify_one();
            self.allow_renew.notified().await;
        }
        self.inner.renew(doc, worker, epoch, now_ms, ttl_ms).await
    }

    async fn release(
        &self,
        doc: &DocId,
        worker: &WorkerId,
        epoch: LeaseEpoch,
    ) -> Result<(), LeaseRefusal> {
        if self.fail_release.load(Ordering::SeqCst) {
            return Err(LeaseRefusal::Unavailable("transient db failure".into()));
        }
        self.inner.release(doc, worker, epoch).await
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
}

#[tokio::test]
async fn queued_release_retry_does_not_release_concurrently_reclaimed_same_epoch() {
    let doc = DocId::new("doc-reclaim-race");
    let clock = Arc::new(ManualClock::default());
    let leases = Arc::new(PausedRenewLeases {
        inner: MemoryDocLeases::new(),
        fail_release: AtomicBool::new(false),
        pause_renew: AtomicBool::new(false),
        renew_entered: tokio::sync::Notify::new(),
        allow_renew: tokio::sync::Notify::new(),
    });
    let worker = Arc::new(
        CellWorker::new(
            WorkerId::new("pod-a").unwrap(),
            0,
            1,
            10_000,
            leases.clone(),
            clock,
        )
        .unwrap(),
    );

    let grant = worker.claim_room(&doc).await.unwrap();
    let epoch = grant.epoch();

    leases.fail_release.store(true, Ordering::SeqCst);
    assert!(worker.release_room(&doc).await.is_err());
    assert_eq!(worker.held_count(), 0);

    leases.fail_release.store(false, Ordering::SeqCst);
    leases.pause_renew.store(true, Ordering::SeqCst);

    let claim_worker = worker.clone();
    let claim_doc = doc.clone();
    let claim_task = tokio::spawn(async move { claim_worker.claim_room(&claim_doc).await });

    leases.renew_entered.notified().await;

    let renew_worker = worker.clone();
    let renew_task = tokio::spawn(async move { renew_worker.renew_all_with_epochs().await });

    for _ in 0..8 {
        tokio::task::yield_now().await;
    }
    leases.allow_renew.notify_one();

    let reclaimed = claim_task.await.unwrap().unwrap();
    assert_eq!(reclaimed.epoch(), epoch);
    let (renewed, evicted) = renew_task.await.unwrap();
    assert_eq!(renewed, 0);
    assert!(evicted.is_empty());

    assert_eq!(worker.held_count(), 1);
    assert_eq!(worker.verify_held(&doc).await, Ok(epoch));
}

struct PausedVersions {
    inner: MemoryVersions,
    pause_newest: AtomicBool,
    newest_entered: tokio::sync::Notify,
    allow_newest: tokio::sync::Notify,
}

#[async_trait]
impl DocVersions for PausedVersions {
    async fn newest(
        &self,
        doc: &DocId,
    ) -> Result<nessa_docs::application::NewestVersion, nessa_docs::application::VersionRefusal>
    {
        if self.pause_newest.swap(false, Ordering::SeqCst) {
            self.newest_entered.notify_one();
            self.allow_newest.notified().await;
        }
        self.inner.newest(doc).await
    }

    async fn left(
        &self,
        doc: &DocId,
    ) -> Result<nessa_docs::application::VersionsLeft, nessa_docs::application::VersionRefusal>
    {
        self.inner.left(doc).await
    }

    async fn has_thread(
        &self,
        doc: &DocId,
        thread: &nessa_docs::domain::ThreadId,
    ) -> Result<bool, nessa_docs::application::VersionRefusal> {
        self.inner.has_thread(doc, thread).await
    }

    async fn record(
        &self,
        doc: &DocId,
        version: nessa_docs::application::NewVersion,
    ) -> Result<u32, nessa_docs::application::VersionRefusal> {
        self.inner.record(doc, version).await
    }
}

#[tokio::test]
async fn cancelled_room_open_marks_lease_releasing_and_releases_on_renew() {
    let doc = DocId::new("doc-cancel-open");
    let ana = PersonId::new("ana");
    let log = Arc::new(MemoryDocLog::default());
    let inner_versions = MemoryVersions::new(200);
    inner_versions.publish(&doc, "seed");
    let versions = Arc::new(PausedVersions {
        inner: inner_versions,
        pause_newest: AtomicBool::new(true),
        newest_entered: tokio::sync::Notify::new(),
        allow_newest: tokio::sync::Notify::new(),
    });
    let access = Arc::new(MemoryAccess::default());
    access.allow(&doc, &ana, Some(AccessAsk::Write));
    let clock = Arc::new(ManualClock::default());
    let leases = Arc::new(MemoryDocLeases::new());

    let worker_a = Arc::new(
        CellWorker::new(
            WorkerId::new("pod-a").unwrap(),
            0,
            1,
            10_000,
            leases.clone(),
            clock.clone(),
        )
        .unwrap(),
    );
    let worker_b = Arc::new(
        CellWorker::new(
            WorkerId::new("pod-b").unwrap(),
            0,
            1,
            10_000,
            leases,
            clock.clone(),
        )
        .unwrap(),
    );

    let docs_a = Arc::new(
        LiveDocs::new(DocPorts {
            merge: Arc::new(YrsMerge),
            log,
            versions: versions.clone(),
            access,
            clock,
            document_bytes: 1024 * 1024,
        })
        .with_cell_worker(worker_a.clone()),
    );

    let join_docs = docs_a.clone();
    let join_doc = doc.clone();
    let join_task =
        tokio::spawn(async move { join_docs.join(&join_doc, caller("ana"), None).await });

    versions.newest_entered.notified().await;
    assert_eq!(worker_a.held_count(), 1);

    join_task.abort();
    let _ = join_task.await;
    assert_eq!(worker_a.held_count(), 0);

    let (renewed, evicted) = worker_a.renew_all_with_epochs().await;
    assert_eq!(renewed, 0);
    assert!(evicted.is_empty());

    assert!(worker_b.claim_room(&doc).await.is_ok());
}
