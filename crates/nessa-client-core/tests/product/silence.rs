use super::fixtures::{peer, signal, Endpoint};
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
const STEP: Duration = Duration::from_millis(200);
const STEPS: u64 = 40;

struct Time(AtomicU64);
impl Time {
    fn pass_until(&self, seen: impl Fn() -> bool) {
        for _ in 0..STEPS {
            self.0.fetch_add(STEP_MS, Ordering::SeqCst);
            thread::sleep(STEP);
            if seen() {
                return;
            }
        }
        panic!("not seen within {STEPS} steps");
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
    clock.pass_until(|| session.failure().is_some());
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
        clock.pass_until(|| seen.try_recv().is_ok());
        thread::sleep(STEP);
    }
    assert_eq!(session.failure(), None);
    session.close().unwrap();
    peer.join();
}
