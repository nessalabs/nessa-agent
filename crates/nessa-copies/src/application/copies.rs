use super::engine::{publisher, Publisher};
use super::lock_again::Listed;
use super::CopyPorts;
use nessa_sync::publishing::application::Turn;
use std::sync::{Mutex, MutexGuard, PoisonError};

pub struct Copies {
    pub(super) ports: CopyPorts,
    pub(super) publisher: Publisher,
    listed: Mutex<Option<Listed>>,
}

impl Copies {
    pub fn new(ports: CopyPorts) -> Self {
        Self {
            publisher: publisher(&ports),
            ports,
            listed: Mutex::default(),
        }
    }

    pub async fn run(&self) {
        self.publisher.run().await;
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
        self.publisher.sign_in_changed();
    }

    pub(super) fn now_ms(&self) -> u64 {
        self.ports.clock.now_ms()
    }

    pub(super) fn listed(&self) -> MutexGuard<'_, Option<Listed>> {
        self.listed.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
