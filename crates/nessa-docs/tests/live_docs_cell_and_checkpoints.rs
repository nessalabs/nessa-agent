use nessa_auth_ports::domain::{AppNamespace, OrganizationId};
use nessa_docs::{
    application::{
        AccessAsk, CellRouteError, CellWorker, DocCheckpoints, DocMerge, DocPorts, LiveDocs, Piece,
    },
    domain::{
        Author, AuthorKind, Caller, CheckpointPolicy, DocId, DocRefusal, PersonId, WorkerId,
        WriterId,
    },
    infrastructure::{LocalDocCheckpoints, YrsMerge},
    stand_ins::{
        ManualClock, MemoryAccess, MemoryDocCheckpoints, MemoryDocLeases, MemoryDocLog,
        MemoryVersions,
    },
};
use nessa_docs_core::edits::Splice;
use std::sync::Arc;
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
