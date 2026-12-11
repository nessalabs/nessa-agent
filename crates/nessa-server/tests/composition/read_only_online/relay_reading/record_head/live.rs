//! A real enrolled device, the normal gateway source and a reopened retained
//! cache. The fixture only controls when the origin commits or revokes.
use super::*;

pub(super) fn wait_for_capture(observed: &Path) {
    let deadline = Instant::now() + WAIT;
    while !observed.exists() {
        assert!(Instant::now() < deadline, "LivePage must reach the origin");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn exercise(joined: bool, revoke: bool) {
    let directory = tempfile::tempdir().unwrap();
    let (mut gateway, device) = Device::start_with(
        directory.path(),
        if joined {
            Gateway::start_relayed_record_pilot
        } else {
            Gateway::start_direct_record_pilot
        },
    );
    let relay = joined.then(|| {
        device.wait_registered();
        device.relay()
    });
    let setup: Setup =
        serde_json::from_slice(&std::fs::read(device.root.join("setup.json")).unwrap()).unwrap();
    let conversation = ConversationId::new(&setup.conversation).unwrap();
    let name = "retained-live.sqlite3";
    let mut cache = device.cache(name);
    assert!(
        completion::finish(|budget| device.read_for(&mut cache, device.address, None, budget, 8))
            .unwrap()
            .complete
    );
    let scope = cache
        .held_joined_record_scope(&device.receiver, &conversation)
        .unwrap()
        .unwrap();
    let RetainedTranscript::Retained(snapshot) = cache
        .transcript_view(
            &device.receiver,
            scope.origin().as_str(),
            &conversation,
            Uuid::nil(),
        )
        .unwrap()
    else {
        panic!("held scope must have a retained transcript");
    };
    let baseline = snapshot.progress().downloaded();
    let access = || ReaderAccess {
        role: ReaderRole::GrantedPeer,
        address: Some(if joined { REFUSED } else { device.address }),
        relay: relay.as_ref(),
        identity: &device.identity,
        pin: device.pin,
        credential: &device.credential,
        receiver: &device.receiver,
        access_epoch: device.access_epoch,
        client_id: "live-records",
    };
    if joined && revoke {
        let unused = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let unavailable = RelayAddress::try_from(unused.local_addr().unwrap().to_string()).unwrap();
        drop(unused);
        let selection = ReaderAccess {
            address: Some(device.address),
            relay: Some(&unavailable),
            ..access()
        };
        assert!(matches!(
            cache.open_live_records(selection, &scope, ReadStop::new(), WAIT),
            Err(ReadFailure::Unreachable)
        ));
    }
    let mut live = cache
        .open_live_records(access(), &scope, ReadStop::new(), WAIT)
        .unwrap();
    let pending = device.root.join("live-head.pending");
    let observed = pending.with_extension("observed");
    std::fs::write(pending, []).unwrap();
    let result = std::thread::scope(|threads| {
        threads.spawn(|| {
            wait_for_capture(&observed);
            if revoke {
                gateway.revoke_record_pilot();
            } else {
                gateway.commit_record_pilot();
            }
        });
        live.retain_next()
    });
    if revoke {
        assert_eq!(live.retain_next(), Err(ReadFailure::Refused));
    }
    drop(live);
    drop(cache);
    let mut reopened = device.cache(name);
    let rows = scoped_raw_rows_after(&device.caches.join(name), &scope, baseline);
    if revoke {
        assert_eq!(result, Err(ReadFailure::Refused));
        assert!(rows.is_empty());
        assert!(matches!(
            reopened.open_live_records(access(), &scope, ReadStop::new(), WAIT),
            Err(ReadFailure::Refused)
        ));
    } else {
        let delivery = result.unwrap();
        assert!(delivery.advanced);
        assert_eq!(delivery.downloaded, baseline + 2);
        assert_eq!(rows.len(), 2);
        let mut live = reopened
            .open_live_records(access(), &scope, ReadStop::new(), WAIT)
            .unwrap();
        let idle = live.retain_next().unwrap();
        assert!(!idle.advanced);
        assert_eq!(
            (idle.downloaded, idle.head),
            (delivery.downloaded, delivery.head)
        );
        drop(live);
        let mut ordinary = device.cache("ordinary-after.sqlite3");
        assert!(
            completion::finish(|budget| device.read_for(
                &mut ordinary,
                device.address,
                None,
                budget,
                8
            ))
            .unwrap()
            .complete
        );
        assert_eq!(
            rows,
            scoped_raw_rows_after(
                &device.caches.join("ordinary-after.sqlite3"),
                &scope,
                baseline
            )
        );
    }
}

#[test]
fn spec_livepage_001_direct_and_relay() {
    exercise(false, false);
    exercise(true, false);
}

#[test]
fn spec_livepage_002_refused() {
    exercise(false, true);
    exercise(true, true);
}

#[test]
fn spec_livepage_004_grant_control() {
    use nessa_client_core::retained::{FollowRule, GrantLiveSelection, FOLLOW_KEEP_MAX};

    let directory = tempfile::tempdir().unwrap();
    let (mut gateway, device) =
        Device::start_with(directory.path(), Gateway::start_direct_record_pilot);
    let setup: Setup =
        serde_json::from_slice(&std::fs::read(device.root.join("setup.json")).unwrap()).unwrap();
    let conversation = ConversationId::new(&setup.conversation).unwrap();
    let name = "retained-live-grant.sqlite3";
    let mut cache = device.cache(name);
    assert!(
        completion::finish(|budget| device.read_for(&mut cache, device.address, None, budget, 8))
            .unwrap()
            .complete
    );
    let scope = cache
        .held_joined_record_scope(&device.receiver, &conversation)
        .unwrap()
        .unwrap();
    let selection = GrantLiveSelection {
        scope: scope.clone(),
        lifetime: ReadStop::new(),
    };
    cache.select_live_grants(move || Some(selection.clone()));
    let rule = FollowRule::new(vec![conversation.to_string()], FOLLOW_KEEP_MAX).unwrap();
    let pending = device.root.join("live-head.pending");
    let observed = pending.with_extension("observed");
    std::fs::write(device.root.join("live-head.pause"), []).unwrap();
    let stop = ReadStop::new();
    let (revoked, observe_revoke) = std::sync::mpsc::channel();
    let mut withdrawn = Vec::new();
    let mut synced = false;
    let receipt = std::thread::scope(|threads| {
        let stop_at_deadline = stop.clone();
        threads.spawn(move || {
            wait_for_capture(&observed);
            gateway.revoke_record_pilot();
            let result = observe_revoke.recv_timeout(Duration::from_secs(8));
            stop_at_deadline.stop();
            assert!(
                result.is_ok(),
                "grant control must withdraw while the live source is still held"
            );
        });
        cache.follow_grants(
            ReaderAccess {
                role: ReaderRole::GrantedPeer,
                address: Some(device.address),
                relay: None,
                identity: &device.identity,
                pin: device.pin,
                credential: &device.credential,
                receiver: &device.receiver,
                access_epoch: device.access_epoch,
                client_id: "live-grant-control",
            },
            &rule,
            &stop,
            Duration::from_secs(30),
            1,
            &mut withdrawn,
            |_| {
                let _ = revoked.send(());
            },
            |_| {
                if !synced {
                    synced = true;
                    std::fs::write(&pending, []).unwrap();
                }
            },
        )
    });
    assert!(matches!(receipt.0, Ok(_) | Err(ReadFailure::Stopped)));
    assert_eq!(withdrawn, [conversation.to_string()]);
    assert!(scoped_raw_rows_after(&device.caches.join(name), &scope, 0).is_empty());
}

#[test]
fn spec_livepage_005_withdrawn_receipt() {
    use nessa_client_core::retained::{FollowRule, FOLLOW_KEEP_MAX};

    let directory = tempfile::tempdir().unwrap();
    let (mut gateway, device) =
        Device::start_with(directory.path(), Gateway::start_direct_record_pilot);
    let setup: Setup =
        serde_json::from_slice(&std::fs::read(device.root.join("setup.json")).unwrap()).unwrap();
    let conversation = ConversationId::new(&setup.conversation).unwrap();
    let name = "retained-live-receipt.sqlite3";
    let mut cache = device.cache(name);
    assert!(
        completion::finish(|budget| device.read_for(&mut cache, device.address, None, budget, 8))
            .unwrap()
            .complete
    );
    let scope = cache
        .held_joined_record_scope(&device.receiver, &conversation)
        .unwrap()
        .unwrap();
    let cache_path = device.caches.join(name);
    let rule = FollowRule::new(vec![conversation.to_string()], FOLLOW_KEEP_MAX).unwrap();
    let access = || ReaderAccess {
        role: ReaderRole::GrantedPeer,
        address: Some(device.address),
        relay: None,
        identity: &device.identity,
        pin: device.pin,
        credential: &device.credential,
        receiver: &device.receiver,
        access_epoch: device.access_epoch,
        client_id: "live-grant-receipt",
    };
    let stop = ReadStop::new();
    let warm = cache.follow_grants(
        access(),
        &rule,
        &stop,
        WAIT,
        1,
        &mut Vec::new(),
        |_| {},
        |count| {
            assert_eq!(count, 1);
            stop.stop();
        },
    );
    assert!(matches!(warm.0, Err(ReadFailure::Stopped)));
    let RetainedTranscript::Retained(snapshot) = cache
        .transcript_view(
            &device.receiver,
            scope.origin().as_str(),
            &conversation,
            Uuid::nil(),
        )
        .unwrap()
    else {
        panic!("the grant follower must retain the selected scope");
    };
    let baseline = snapshot.progress().downloaded();
    let original = scoped_raw_rows_after(&cache_path, &scope, 0);
    gateway.commit_record_pilot();
    let captured = cache
        .capture_live_grant_for_test(access(), &scope, ReadStop::new(), WAIT)
        .unwrap();
    assert!(
        captured.target() > baseline,
        "the held receipt must contain new records"
    );
    assert_eq!(
        captured.exchanges(),
        1,
        "one authenticated live page uses one request/reply after the binding is ready"
    );
    assert_eq!(scoped_raw_rows_after(&cache_path, &scope, 0), original);
    gateway.revoke_record_pilot();
    let mut withdrawn = Vec::new();
    let stop = ReadStop::new();
    let revoke = cache.follow_grants(
        access(),
        &rule,
        &stop,
        WAIT,
        1,
        &mut withdrawn,
        |_| stop.stop(),
        |_| {},
    );
    assert!(matches!(revoke.0, Ok(_) | Err(ReadFailure::Stopped)));
    assert_eq!(withdrawn, [conversation.to_string()]);
    assert_eq!(
        captured.publish(&mut cache, &ReadStop::new()),
        Err(ReadFailure::Refused)
    );
    assert!(scoped_raw_rows_after(&cache_path, &scope, 0).is_empty());
}

#[test]
fn spec_livepage_007_changed_grant_revision() {
    use nessa_client_core::retained::{FollowRule, FOLLOW_KEEP_MAX};

    let directory = tempfile::tempdir().unwrap();
    let (mut gateway, device) =
        Device::start_with(directory.path(), Gateway::start_direct_record_pilot);
    let setup: Setup =
        serde_json::from_slice(&std::fs::read(device.root.join("setup.json")).unwrap()).unwrap();
    let conversation = ConversationId::new(&setup.conversation).unwrap();
    let name = "retained-live-revision.sqlite3";
    let mut cache = device.cache(name);
    assert!(
        completion::finish(|budget| device.read_for(&mut cache, device.address, None, budget, 8))
            .unwrap()
            .complete
    );
    let scope = cache
        .held_joined_record_scope(&device.receiver, &conversation)
        .unwrap()
        .unwrap();
    let cache_path = device.caches.join(name);
    let rule = FollowRule::new(vec![conversation.to_string()], FOLLOW_KEEP_MAX).unwrap();
    let access = || ReaderAccess {
        role: ReaderRole::GrantedPeer,
        address: Some(device.address),
        relay: None,
        identity: &device.identity,
        pin: device.pin,
        credential: &device.credential,
        receiver: &device.receiver,
        access_epoch: device.access_epoch,
        client_id: "live-grant-revision",
    };
    let stop = ReadStop::new();
    let warm = cache.follow_grants(
        access(),
        &rule,
        &stop,
        WAIT,
        1,
        &mut Vec::new(),
        |_| {},
        |count| {
            assert_eq!(count, 1);
            stop.stop();
        },
    );
    assert!(matches!(warm.0, Err(ReadFailure::Stopped)));
    let original = scoped_raw_rows_after(&cache_path, &scope, 0);
    gateway.commit_record_pilot();
    let stale = cache
        .capture_live_grant_for_test(access(), &scope, ReadStop::new(), WAIT)
        .unwrap();
    let first_target = stale.target();
    cache.bump_live_grant_revision_for_test(&scope);
    assert_eq!(stale.publish(&mut cache, &ReadStop::new()), Ok(false));
    assert_eq!(scoped_raw_rows_after(&cache_path, &scope, 0), original);

    gateway.commit_record_pilot();
    let fresh = cache
        .capture_live_grant_for_test(access(), &scope, ReadStop::new(), WAIT)
        .unwrap();
    let second_target = fresh.target();
    assert!(second_target > first_target);
    assert_eq!(fresh.publish(&mut cache, &ReadStop::new()), Ok(true));
    let RetainedTranscript::Retained(view) = cache
        .transcript_view(
            &device.receiver,
            scope.origin().as_str(),
            &conversation,
            Uuid::nil(),
        )
        .unwrap()
    else {
        panic!("the revised grant must still have a readable transcript");
    };
    assert_eq!(view.progress().downloaded(), second_target);
}
