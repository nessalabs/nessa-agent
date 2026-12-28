use super::*;
use nessa_sync::replication::domain::Id;

fn worker(accepted: bool) -> GrantLiveWorker {
    let (requests, _) = mpsc::sync_channel(1);
    let (_, replies) = mpsc::sync_channel(1);
    GrantLiveWorker {
        stop: ReadStop::new(),
        requests,
        replies,
        parked_reply: None,
        armed: false,
        accepted,
    }
}

fn accepted_schedule() -> GrantLiveSchedule {
    let id = |value: &str| Id::new(value).unwrap();
    GrantLiveSchedule {
        selection: GrantLiveSelection {
            scope: Scope::new(
                id("receiver"),
                id("origin"),
                id("chat"),
                id("incarnation"),
                id("schema"),
                id("epoch"),
            ),
            lifetime: ReadStop::new(),
        },
        worker: Some(worker(true)),
        retry_at_ms: None,
        blocked: false,
    }
}

#[test]
fn transport_outage_releases_product_until_new_live_acceptance() {
    let mut schedule = accepted_schedule();
    assert!(schedule.owns("chat"));
    assert_eq!(
        schedule.finish_attempt(ReadFailure::Unreachable, 100),
        Ok(())
    );
    assert!(!schedule.owns("chat"));
    assert_eq!(schedule.retry_at_ms, Some(600));
    assert!(!schedule.gave_up(&schedule.selection));

    schedule.worker = Some(worker(false));
    assert!(!schedule.owns("chat"));
    schedule.worker = Some(worker(true));
    assert!(schedule.owns("chat"));
    assert_eq!(schedule.finish_attempt(ReadFailure::Refused, 600), Ok(()));
    assert!(schedule.owns("chat"));
    assert!(schedule.blocked);
    assert!(!schedule.gave_up(&schedule.selection));
    assert_eq!(schedule.retry_at_ms, None);
}

#[test]
fn accepted_live_worker_forwards_replica_failures_to_the_poller() {
    for failure in [
        ReadFailure::ResetRequired,
        ReadFailure::CacheDamaged,
        ReadFailure::Cache,
        ReadFailure::CacheUncertain,
        ReadFailure::Quota,
    ] {
        let mut schedule = accepted_schedule();
        let reader = schedule.worker.as_ref().unwrap().stop.clone();
        assert_eq!(schedule.finish_attempt(failure, 100), Err(failure));
        assert!(reader.is_stopped());
        assert!(!schedule.owns("chat"));
        assert_eq!(schedule.retry_at_ms, None);
    }
}

#[test]
fn rejected_or_malformed_carrier_leaves_the_product_route_available() {
    let mut schedule = accepted_schedule();
    schedule.worker = Some(worker(false));
    let selected = schedule.selection.clone();
    assert!(!schedule.gave_up(&selected));
    assert_eq!(schedule.finish_attempt(ReadFailure::Refused, 0), Ok(()));
    assert!(!schedule.owns("chat"));
    assert_eq!(schedule.retry_at_ms, None);
    assert!(schedule.gave_up(&selected));
    let again = GrantLiveSelection {
        lifetime: ReadStop::new(),
        ..selected
    };
    assert!(!schedule.gave_up(&again));

    for failure in [
        ReadFailure::Protocol,
        ReadFailure::Stopped,
        ReadFailure::Away,
    ] {
        let mut schedule = accepted_schedule();
        assert_eq!(schedule.finish_attempt(failure, 0), Ok(()));
        assert!(!schedule.owns("chat"));
        assert_eq!(
            schedule.retry_at_ms,
            (failure == ReadFailure::Away).then_some(500)
        );
    }
}

#[tokio::test]
async fn retained_source_head_behind_reaches_the_grant_loop() {
    use crate::read_only_sync::infrastructure::cache::fixtures::{
        cache_path, plan, source_records, FixedClock,
    };
    use crate::retained::ReaderRole;
    use nessa_auth_pairing::{adapters::pairing::NativeIdentity, adapters::pairing::OsEntropy};

    struct Still;
    impl MonotonicClock for Still {
        fn elapsed_ms(&self) -> u64 {
            0
        }
    }

    let root = tempfile::tempdir().unwrap();
    let (scope, records) = source_records(root.path()).await;
    let mut cache = RetainedCache::open(
        &cache_path(root.path(), "ahead.sqlite3"),
        Arc::new(FixedClock),
        Arc::new(Still),
    )
    .unwrap();
    cache.cache.apply(plan(&scope, 0, records)).unwrap();
    cache
        .cache
        .commit_grant_entries(
            scope.receiver().as_str(),
            "grant-log:1",
            &[(
                scope.stream().as_str().to_owned(),
                false,
                Some("{}".to_owned()),
                1,
            )],
        )
        .unwrap();

    let pending = cache.prepare_grant_page(&scope).unwrap().unwrap();
    let saved = pending.saved.downloaded;
    assert!(saved > 0);
    let page = OpenedPage {
        request: pending.request.clone(),
        target: saved - 1,
        records: Vec::new(),
    };
    let (outgoing, replies) = mpsc::sync_channel(1);
    assert!(outgoing
        .try_send(LiveReadEvent::Page(Box::new(ReceivedPage {
            pending,
            page
        })))
        .is_ok());
    let selection = GrantLiveSelection {
        scope: scope.clone(),
        lifetime: ReadStop::new(),
    };
    let mut worker = worker(true);
    worker.armed = true;
    worker.replies = replies;
    let mut schedule = Some(GrantLiveSchedule {
        selection: selection.clone(),
        worker: Some(worker),
        retry_at_ms: None,
        blocked: false,
    });
    let running = schedule.as_mut().unwrap();
    assert!(running.can_park(&selection));
    let replaced = GrantLiveSelection {
        scope: selection.scope.clone(),
        lifetime: ReadStop::new(),
    };
    assert!(!running.can_park(&replaced));
    running.park_reply(Duration::ZERO);
    assert!(running.worker.as_ref().unwrap().parked_reply.is_some());

    let identity = NativeIdentity::generate(&mut OsEntropy).unwrap();
    let access = ReaderAccess {
        role: ReaderRole::GrantedPeer,
        address: Some(SocketAddr::from(([127, 0, 0, 1], 1))),
        relay: None,
        identity: &identity,
        pin: [0; 44],
        credential: "credential",
        receiver: scope.receiver().as_str(),
        access_epoch: 1,
        client_id: "retained-recovery-test",
    };
    assert_eq!(
        thread::scope(|workers| cache.service_live_grant(
            workers,
            access,
            Some(selection),
            &mut schedule,
            Duration::from_secs(1),
        )),
        Err(ReadFailure::ResetRequired)
    );
    assert!(!schedule.unwrap().owns(scope.stream().as_str()));
    assert_eq!(
        cache
            .prepare_grant_page(&scope)
            .unwrap()
            .unwrap()
            .saved
            .downloaded,
        saved
    );
}
