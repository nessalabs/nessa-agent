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
        address: if joined { REFUSED } else { device.address },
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
            address: device.address,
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
