use super::fixtures::{peer, receive, signal, Endpoint};
use crate::product::{
    LocalProductConnector, ProductFailure, ProductLimits, ProductSession, ThreadProductWake,
};
use nessa_product_values::shapes::ConnectionCloseReason;
use nessa_protocol::clock::Clock;
use nessa_protocol::product_contract::ConnectionOutcome;
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};
use std::thread;
use std::time::Duration;

const STEP_MS: u64 = 5_000;

struct Time(AtomicU64);
impl Time {
    fn pass(&self, steps: u64) {
        for _ in 0..steps {
            self.0.fetch_add(STEP_MS, Ordering::SeqCst);
            thread::sleep(Duration::from_millis(100));
        }
    }
}
impl Clock for Time {
    fn elapsed_ms(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

fn open(endpoint: Endpoint) -> (ProductSession, Arc<Time>) {
    let clock = Arc::new(Time(AtomicU64::new(0)));
    let session = ProductSession::prepare(
        Some(endpoint.address),
        endpoint.identity,
        endpoint.pin,
        "credential".into(),
        "phone-instance".into(),
        Arc::new(LocalProductConnector::default()),
        clock.clone(),
        Arc::new(ThreadProductWake::default()),
        ProductLimits::default(),
    );
    session.start().unwrap();
    session.wait_ready().unwrap();
    (session, clock)
}

#[test]
fn spec_call_012_gone_gateway() {
    let (endpoint, peer) = peer(|wire| {
        assert_eq!(wire.request().unwrap().method, "connection.get");
        assert!(wire.request().is_none());
    });
    let (session, clock) = open(endpoint);
    clock.pass(7);
    let gone = ProductFailure::Closed(Some(ConnectionCloseReason::TransportInterrupted));
    assert_eq!(session.failure(), Some(gone));
    assert_eq!(
        gone.connection_outcome(),
        Some(ConnectionOutcome::Retryable)
    );
    assert_eq!(session.close(), Err(gone));
    peer.join();
}

#[test]
fn spec_call_012_quiet_gateway() {
    let (asked, seen) = signal();
    let (endpoint, peer) = peer(move |wire| {
        while let Some(request) = wire.request() {
            assert_eq!(request.method, "connection.get");
            wire.response(&request.id);
            asked.send(()).unwrap();
        }
    });
    let (session, clock) = open(endpoint);
    for _ in 0..3 {
        clock.pass(4);
        receive(&seen);
        thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(session.failure(), None);
    session.close().unwrap();
    peer.join();
}
