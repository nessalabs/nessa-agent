use super::engine::{publisher, Publisher};
use super::CopyPorts;
use nessa_sync::publishing::application::Turn;
use std::sync::atomic::{AtomicU32, Ordering};

pub struct Copies {
    pub(super) ports: CopyPorts,
    pub(super) publisher: Publisher,
    departures: AtomicU32,
}

pub(super) struct Departure<'a>(&'a AtomicU32);

impl Drop for Departure<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Copies {
    pub fn new(ports: CopyPorts) -> Self {
        Self {
            publisher: publisher(&ports),
            ports,
            departures: AtomicU32::new(0),
        }
    }

    pub async fn run(&self) {
        nessa_telemetry::background("copies", self.publisher.run()).await;
    }

    pub async fn work(&self) -> Turn {
        self.publisher.work().await
    }

    pub fn artifacts_changed(&self) {
        self.publisher.source_changed();
    }

    pub fn look_now(&self) {
        self.publisher.look_now();
    }

    pub fn is_waiting(&self) -> bool {
        self.publisher.waiting().is_some()
    }

    pub fn sign_in_changed(&self) {
        if self.departures.load(Ordering::SeqCst) == 0 {
            self.publisher.sign_in_changed();
        }
    }

    pub(super) fn departure(&self) -> Departure<'_> {
        self.departures.fetch_add(1, Ordering::SeqCst);
        Departure(&self.departures)
    }

    pub(super) fn now_ms(&self) -> u64 {
        self.ports.clock.now_ms()
    }
}
