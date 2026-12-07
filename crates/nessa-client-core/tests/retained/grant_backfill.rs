use super::*;
use crate::read_only_sync::infrastructure::cache::fixtures::{
    cache_path, plan, source_records, FixedClock,
};
use nessa_sync::replication::application::ReplicaStore;

struct Still;
impl super::super::super::MonotonicClock for Still {
    fn elapsed_ms(&self) -> u64 {
        0
    }
}

async fn granted() -> (
    tempfile::TempDir,
    RetainedCache,
    super::super::super::Scope,
    Vec<nessa_sync::replication::domain::Record>,
) {
    let root = tempfile::tempdir().unwrap();
    let (scope, mut records) = source_records(root.path()).await;
    let rest = records.split_off(1);
    let mut cache = RetainedCache::open(
        &cache_path(root.path(), "product-backfill.sqlite3"),
        Arc::new(FixedClock),
        Arc::new(Still),
    )
    .unwrap();
    cache.cache.apply(plan(&scope, 0, records)).unwrap();
    commit_grant(&mut cache, &scope, 1);
    (root, cache, scope, rest)
}

fn commit_grant(cache: &mut RetainedCache, scope: &super::super::super::Scope, revision: i64) {
    cache
        .cache
        .commit_grant_entries(
            scope.receiver().as_str(),
            "grant-log",
            revision as u64,
            &[(
                scope.stream().as_str().to_owned(),
                false,
                Some("{}".to_owned()),
                revision,
            )],
        )
        .unwrap();
}

fn receive(
    cache: &mut RetainedCache,
    pending: PendingPage,
    fetched: Result<Fetched, ReadFailure>,
    lifetime: &ReadStop,
) -> Result<Option<(String, CopyStop)>, ReadFailure> {
    thread::scope(|threads| {
        let (sender, reply) = mpsc::sync_channel(1);
        assert!(sender
            .try_send(WorkerReply::Read(Box::new((
                ProductRead::Held(pending),
                fetched
            ))))
            .is_ok());
        ProductBackfill {
            stop: ReadStop::new(),
            worker: threads.spawn(|| {}),
            request: None,
            reply,
            pending: None,
        }
        .receive(cache, lifetime, None)
    })
}

fn mailbox<'scope, 'env: 'scope>(
    workers: &'scope thread::Scope<'scope, 'env>,
) -> (
    ProductBackfill<'scope>,
    Receiver<ProductRead>,
    SyncSender<WorkerReply>,
) {
    let (request, requests) = mpsc::sync_channel(1);
    let (replies, reply) = mpsc::sync_channel(1);
    (
        ProductBackfill {
            stop: ReadStop::new(),
            worker: workers.spawn(|| {}),
            request: Some(request),
            reply,
            pending: None,
        },
        requests,
        replies,
    )
}

#[tokio::test]
async fn product_page_uses_the_exact_current_grant_and_checkpoint() {
    let (_root, mut cache, scope, records) = granted().await;
    let head = records.last().unwrap().position;
    let original = cache.prepare_grant_page(&scope).unwrap().unwrap();
    let old = Page {
        request: original.request.for_target(head),
        records: records.clone(),
    };

    commit_grant(&mut cache, &scope, 2);
    let lifetime = ReadStop::new();
    assert_eq!(
        receive(&mut cache, original, Ok(Fetched::Page(old)), &lifetime),
        Ok(Some((scope.stream().as_str().to_owned(), CopyStop::More)))
    );
    let current = cache.prepare_grant_page(&scope).unwrap().unwrap();
    assert_eq!(current.request.after, 1);

    let first = records.into_iter().next().unwrap();
    let committed = first.position;
    let page = Page {
        request: current.request.for_target(head),
        records: vec![first],
    };
    let expected = if committed < head {
        CopyStop::More
    } else {
        CopyStop::Held
    };
    assert_eq!(
        receive(&mut cache, current, Ok(Fetched::Page(page)), &lifetime),
        Ok(Some((scope.stream().as_str().to_owned(), expected)))
    );
    assert_eq!(
        cache
            .prepare_grant_page(&scope)
            .unwrap()
            .unwrap()
            .request
            .after,
        committed
    );
}

#[tokio::test]
async fn product_copy_ignores_an_old_error_and_forwards_a_current_reset() {
    let (_root, mut cache, scope, _) = granted().await;
    let old = cache.prepare_grant_page(&scope).unwrap().unwrap();
    commit_grant(&mut cache, &scope, 2);
    let lifetime = ReadStop::new();
    assert_eq!(
        receive(&mut cache, old, Err(ReadFailure::ResetRequired), &lifetime),
        Ok(Some((scope.stream().as_str().to_owned(), CopyStop::More)))
    );
    let current = cache.prepare_grant_page(&scope).unwrap().unwrap();
    assert_eq!(
        receive(
            &mut cache,
            current,
            Err(ReadFailure::ResetRequired),
            &lifetime
        ),
        Err(ReadFailure::ResetRequired)
    );
}

#[tokio::test]
async fn one_ready_view_is_retried_after_transient_product_worker_failure() {
    use crate::read_only_sync::infrastructure::gateway::tests::session::{connect, peer};
    use crate::retained::{DeferredProductReads, FollowedChat};
    use std::time::{Duration, Instant};

    let (_root, mut cache, scope, records) = granted().await;
    use nessa_sync::replication::catalogue::{
        CataloguePagePlan, CatalogueStore, ManifestPage, ManifestRequest,
    };
    let catalogue = super::super::super::Scope::new(
        scope.receiver().clone(),
        scope.origin().clone(),
        Id::new("catalogue").unwrap(),
        Id::new("catalogue-incarnation").unwrap(),
        Id::new("catalogue-schema").unwrap(),
        scope.access_epoch().clone(),
    );
    let pass = CatalogueStore::begin(&mut cache.cache, &catalogue, None, 1)
        .unwrap()
        .active
        .unwrap();
    CatalogueStore::apply_page(
        &mut cache.cache,
        CataloguePagePlan::new(
            ManifestPage {
                request: ManifestRequest {
                    pass,
                    max_entries: 1,
                },
                entries: vec![],
                has_more: false,
            },
            vec![],
            vec![],
        )
        .unwrap(),
    )
    .unwrap();
    let stream = scope.stream().as_str().to_owned();
    let present = vec![(stream.clone(), "{}".to_owned(), 1)];
    let (endpoint, gateway) = peer(|socket| while socket.read_text().is_some() {});
    let mut views = vec![FollowedChat {
        connection: GatewayConnection::new(connect(&endpoint)),
        conversation: stream,
        pending: true,
    }];
    let mut access = endpoint.reader_access();
    access.receiver = scope.receiver().as_str();
    let stop = ReadStop::new();
    thread::scope(|workers| {
        let (worker, requests, replies) = mailbox(workers);
        let mut backfill = DeferredProductReads {
            worker: Some(worker),
            ..Default::default()
        };
        cache
            .service_product_backfill(
                workers,
                access,
                &stop,
                &present,
                &mut views,
                None,
                &mut backfill,
            )
            .unwrap();
        assert!(!views[0].pending);
        let pending = requests.try_recv().unwrap();
        assert!(replies
            .try_send(WorkerReply::Read(Box::new((
                pending,
                Err(ReadFailure::Unreachable)
            ))))
            .is_ok());
        cache
            .service_product_backfill(
                workers,
                access,
                &stop,
                &present,
                &mut views,
                None,
                &mut backfill,
            )
            .unwrap();
        assert!(views[0].pending);
        let deadline = Instant::now() + Duration::from_secs(3);
        while backfill.worker.is_some() && Instant::now() < deadline {
            backfill.reserve_slot(true, &mut views);
            thread::yield_now();
        }
        assert!(backfill.worker.is_none());

        let (worker, retry, replies) = mailbox(workers);
        backfill.worker = Some(worker);
        cache
            .service_product_backfill(
                workers,
                access,
                &stop,
                &present,
                &mut views,
                None,
                &mut backfill,
            )
            .unwrap();
        let pending = retry.try_recv().unwrap();
        let ProductRead::Held(ref held) = pending else {
            panic!("ready Product view uses the held grant");
        };
        let first = records.into_iter().next().unwrap();
        let committed = first.position;
        let page = Page {
            request: held.request.for_target(committed),
            records: vec![first],
        };
        assert!(replies
            .try_send(WorkerReply::Read(Box::new((
                pending,
                Ok(Fetched::Page(page))
            ))))
            .is_ok());
        cache
            .service_product_backfill(
                workers,
                access,
                &stop,
                &present,
                &mut views,
                None,
                &mut backfill,
            )
            .unwrap();
        assert!(!views[0].pending);
        assert_eq!(
            cache
                .prepare_grant_page(&scope)
                .unwrap()
                .unwrap()
                .request
                .after,
            committed
        );
    });
    drop(views);
    gateway.join().unwrap();
}

#[tokio::test]
async fn interrupted_grant_copy_reuses_the_saved_record_prefix_and_grant_cursor() {
    use crate::read_only_sync::infrastructure::gateway::tests::session::{connect, peer};
    use crate::retained::{DeferredProductReads, PendingGrant};

    let root = tempfile::tempdir().unwrap();
    let (scope, records) = source_records(root.path()).await;
    let path = cache_path(root.path(), "warm-grant.sqlite3");
    let open = || RetainedCache::open(&path, Arc::new(FixedClock), Arc::new(Still)).unwrap();
    let mut cache = open();
    let receiver = scope.receiver().as_str();
    let conversation = scope.stream().as_str();
    cache
        .cache
        .commit_grant_entries(receiver, "grant-log", 1, &[])
        .unwrap();
    let frame = || {
        PendingGrant::stage(
            "grant-log".to_owned(),
            2,
            vec![(conversation.to_owned(), false, Some("read".to_owned()), 2)],
            &[],
            true,
            None,
        )
    };
    let (endpoint, gateway) = peer(|socket| while socket.read_text().is_some() {});
    drop(connect(&endpoint));
    let mut access = endpoint.reader_access();
    access.receiver = receiver;
    let stop = ReadStop::new();
    let head = records.last().unwrap().position;
    let first = records.first().unwrap();
    let next = thread::scope(|workers| {
        let (worker, requests, replies) = mailbox(workers);
        let mut backfill = DeferredProductReads {
            worker: Some(worker),
            ..Default::default()
        };
        let mut frame = frame();
        let mut service = || {
            cache
                .service_grant_copy(
                    workers,
                    access,
                    &stop,
                    &mut frame,
                    &mut backfill,
                    &mut Vec::new(),
                    &mut |_| {},
                )
                .unwrap()
        };
        service();
        let request = requests.try_recv().unwrap();
        let ProductRead::Grant(ref pending) = request else {
            panic!("the warm frame needs its first record page");
        };
        assert!(pending.saved.is_none());
        let page = Page {
            request: OpenPageRequest {
                scope: scope.clone(),
                after: 0,
                max_records: pending.limits.max_records(),
                max_payload_bytes: pending.limits.max_payload_bytes(),
                max_record_bytes: pending.limits.max_record_bytes(),
            }
            .for_target(head),
            records: vec![first.clone()],
        };
        assert!(replies
            .try_send(WorkerReply::Read(Box::new((
                request,
                Ok(Fetched::Page(page))
            ))))
            .is_ok());
        service();
        requests.try_recv().unwrap()
    });
    let ProductRead::Grant(ref pending) = next else {
        panic!("a partial transcript still has records to fetch");
    };
    assert_eq!(pending.saved.as_ref().unwrap().downloaded, first.position);
    drop(cache);

    let mut reopened = open();
    assert_eq!(
        reopened.cache.grant_cursor(receiver).unwrap(),
        Some(("grant-log".into(), 1))
    );
    assert!(!reopened.cache.has_grant(receiver, conversation).unwrap());
    thread::scope(|workers| {
        let (worker, requests, replies) = mailbox(workers);
        let mut backfill = DeferredProductReads {
            worker: Some(worker),
            ..Default::default()
        };
        let mut frame = frame();
        assert!(replies
            .try_send(WorkerReply::Read(Box::new((
                next,
                Err(ReadFailure::Protocol)
            ))))
            .is_ok());
        reopened
            .service_grant_copy(
                workers,
                access,
                &stop,
                &mut frame,
                &mut backfill,
                &mut Vec::new(),
                &mut |_| {},
            )
            .unwrap();
        let mut after = first.position;
        for record in &records[1..] {
            let resumed = requests.try_recv().unwrap();
            let ProductRead::Grant(ref pending) = resumed else {
                panic!("the fresh frame resumes the staged grant");
            };
            assert_eq!(pending.saved.as_ref().unwrap().downloaded, after);
            let page = Page {
                request: OpenPageRequest {
                    scope: scope.clone(),
                    after,
                    max_records: pending.limits.max_records(),
                    max_payload_bytes: pending.limits.max_payload_bytes(),
                    max_record_bytes: pending.limits.max_record_bytes(),
                }
                .for_target(head),
                records: vec![record.clone()],
            };
            assert!(replies
                .try_send(WorkerReply::Read(Box::new((
                    resumed,
                    Ok(Fetched::Page(page))
                ))))
                .is_ok());
            reopened
                .service_grant_copy(
                    workers,
                    access,
                    &stop,
                    &mut frame,
                    &mut backfill,
                    &mut Vec::new(),
                    &mut |_| {},
                )
                .unwrap();
            after = record.position;
        }
        assert!(frame.next_copy().is_none());
        let saved = reopened.cache.cached_progress(&scope).unwrap().unwrap();
        assert_eq!(saved.downloaded, head);
        assert_eq!(saved.applied, head);
    });
    let stored = nessa_local_database::rusqlite::Connection::open_with_flags(
        &path,
        nessa_local_database::rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    let count: i64 = stored
        .query_row(
            "SELECT COUNT(*) FROM transcript_records WHERE receiver = ?1 AND stream = ?2",
            [receiver, conversation],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(usize::try_from(count).unwrap(), records.len());
    drop(endpoint);
    gateway.join().unwrap();
}

#[tokio::test]
async fn a_stopped_warm_grant_cannot_create_an_empty_checkpoint() {
    use crate::read_only_sync::infrastructure::cache::CheckpointAccess;

    let root = tempfile::tempdir().unwrap();
    let (scope, _) = source_records(root.path()).await;
    let path = cache_path(root.path(), "stopped-grant.sqlite3");
    let mut cache = RetainedCache::open(&path, Arc::new(FixedClock), Arc::new(Still)).unwrap();
    let stop = ReadStop::new();
    stop.stop();
    assert_eq!(
        cache.publish_record_plan(&scope, 0, CheckpointAccess::Normal, &stop, |_| Ok((
            0, None
        ))),
        Err(ReadFailure::Stopped)
    );
    assert!(cache
        .transcript_origin(scope.receiver().as_str(), scope.stream().as_str())
        .unwrap()
        .is_none());
}
