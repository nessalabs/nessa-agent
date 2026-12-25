use super::fixtures::{open, peer_ready, ready, receive, signal};
use crate::product::{ProductCompletion, ProductFailure, ProductLimits};
use nessa_protocol::pairing::MAX_PROTECTED_RESPONSE_BYTES;
use std::thread;
use std::time::Duration;

fn limits(request_ms: u64) -> ProductLimits {
    ProductLimits::new(
        4,
        1,
        MAX_PROTECTED_RESPONSE_BYTES,
        5,
        request_ms,
        2_000,
        500,
    )
    .unwrap()
}

#[test]
fn spec_call_013_waits_as_long() {
    let mut offered = ready();
    offered.methods = ["sessions.send", "sessions.list", "turns.stop"]
        .map(String::from)
        .to_vec();
    let (endpoint, peer) = peer_ready(offered, |wire| {
        let send = wire.request().unwrap();
        assert_eq!(send.method, "sessions.send");
        thread::sleep(Duration::from_millis(300));
        let stop = wire.request().unwrap();
        assert_eq!(stop.method, "turns.stop");
        wire.response(&stop.id);
        let list = wire.request().unwrap();
        wire.response(&list.id);
        wire.response(&send.id);
        assert!(wire.request().is_none());
    });
    let session = open(endpoint, limits(150));
    let send = session.request("sessions.send", "{}").unwrap();
    let stop = session.request("turns.stop", "{}").unwrap();
    let answered = |completion: &ProductCompletion| matches!(completion, ProductCompletion::Response(response) if response.ok);
    assert!(answered(stop.wait().value()));
    let list = session.request("sessions.list", "{}").unwrap();
    assert!(answered(list.wait().value()));
    assert!(answered(send.wait().value()));
    session.close().unwrap();
    peer.join();
}

#[test]
fn spec_call_013_late_answer() {
    let (seen, taken) = signal();
    let (endpoint, peer) = peer_ready(ready(), move |wire| {
        let late = wire.request().unwrap();
        seen.send(()).unwrap();
        let next = wire.request().unwrap();
        wire.response(&late.id);
        wire.response(&next.id);
        assert!(wire.request().is_none());
    });
    let session = open(endpoint, limits(300));
    let late = session.request("sessions.list", "{}").unwrap();
    receive(&taken);
    assert_eq!(
        late.wait().value(),
        &ProductCompletion::Uncertain(ProductFailure::TimedOut)
    );
    let next = session.request("sessions.list", "{}").unwrap();
    assert!(matches!(
        next.wait().value(),
        ProductCompletion::Response(_)
    ));
    assert_eq!(session.failure(), None);
    session.close().unwrap();
    peer.join();
}

#[test]
fn spec_call_013_one_at_a_time() {
    let mut offered = ready();
    offered.methods = vec!["artifacts.read".into(), "sessions.list".into()];
    let (endpoint, peer) = peer_ready(offered, |wire| {
        let first = wire.request().unwrap();
        assert_eq!(
            (first.id.as_str(), first.method.as_str()),
            ("1", "artifacts.read")
        );
        let other = wire.request().unwrap();
        assert_eq!(
            (other.id.as_str(), other.method.as_str()),
            ("3", "sessions.list")
        );
        wire.response(&other.id);
        wire.response(&first.id);
        let second = wire.request().unwrap();
        assert_eq!(second.id, "2");
        wire.response(&second.id);
        assert!(wire.request().is_none());
    });
    let session = open(endpoint, limits(2_000));
    let first = session.request("artifacts.read", "{}").unwrap();
    let second = session.request("artifacts.read", "{}").unwrap();
    let other = session.request("sessions.list", "{}").unwrap();
    for ticket in [other, first, second] {
        assert!(matches!(
            ticket.wait().value(),
            ProductCompletion::Response(_)
        ));
    }
    session.close().unwrap();
    peer.join();
}

#[test]
fn spec_call_013_controls_at_once() {
    let mut offered = ready();
    offered.methods = vec!["turns.stop".into(), "sessions.list".into()];
    let (endpoint, peer) = peer_ready(offered, |wire| {
        let stops: Vec<_> = (0..4).map(|_| wire.request().unwrap()).collect();
        assert!(stops.iter().all(|stop| stop.method == "turns.stop"));
        let other = wire.request().unwrap();
        assert_eq!(other.method, "sessions.list");
        wire.response(&other.id);
        wire.response(&stops[2].id);
        let fifth = wire.request().unwrap();
        assert_eq!(
            (fifth.id.as_str(), fifth.method.as_str()),
            ("5", "turns.stop")
        );
        for stop in [&stops[0], &stops[1], &stops[3], &fifth] {
            wire.response(&stop.id);
        }
        assert!(wire.request().is_none());
    });
    let limits =
        ProductLimits::new(8, 1, MAX_PROTECTED_RESPONSE_BYTES, 5, 2_000, 2_000, 500).unwrap();
    let session = open(endpoint, limits);
    let mut calls: Vec<_> = (0..5)
        .map(|_| session.request("turns.stop", "{}").unwrap())
        .collect();
    calls.push(session.request("sessions.list", "{}").unwrap());
    for ticket in calls {
        assert!(matches!(
            ticket.wait().value(),
            ProductCompletion::Response(response) if response.ok
        ));
    }
    session.close().unwrap();
    peer.join();
}
