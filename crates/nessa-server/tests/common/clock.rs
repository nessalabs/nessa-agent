use nessa_auth::application::ports::Clock;
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};

pub struct FixedClock(pub u64);

impl Clock for FixedClock {
    fn unix_milliseconds(&self) -> u64 {
        self.0
    }
}

pub struct AtomicClock(AtomicU64);

impl AtomicClock {
    pub fn new(unix_milliseconds: u64) -> Self {
        Self(AtomicU64::new(unix_milliseconds))
    }

    pub fn arc(unix_milliseconds: u64) -> Arc<Self> {
        Arc::new(Self::new(unix_milliseconds))
    }

    pub fn set(&self, unix_milliseconds: u64) {
        self.0.store(unix_milliseconds, Ordering::SeqCst);
    }

    pub fn advance(&self, delta_ms: u64) {
        self.0.fetch_add(delta_ms, Ordering::SeqCst);
    }
}

impl Clock for AtomicClock {
    fn unix_milliseconds(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}
