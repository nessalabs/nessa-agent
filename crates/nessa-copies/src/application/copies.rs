use super::engine::{publisher, Publisher};
use super::lock_again::Listed;
use super::CopyPorts;
use nessa_sync::publishing::application::Turn;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

pub struct Copies {
    pub(super) ports: CopyPorts,
    pub(super) publisher: Publisher,
    listed: Mutex<Option<Listed>>,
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
            listed: Mutex::default(),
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

    pub fn sign_in_changed(&self) {
        *self.listed() = None;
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

    pub(super) fn listed(&self) -> MutexGuard<'_, Option<Listed>> {
        self.listed.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
