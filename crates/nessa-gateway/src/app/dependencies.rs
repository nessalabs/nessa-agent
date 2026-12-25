use crate::timer::clock;
use nessa_protocol::clock::Clock;
use std::{sync::Arc, time::Instant};

/// Typed constructor inputs. Clone shares one application's dependencies.
#[derive(Clone)]
pub struct RuntimeDependencies {
    pub clock: Arc<dyn Clock>,
}

impl RuntimeDependencies {
    pub fn fixed_uptime(milliseconds: u64) -> Self {
        Self {
            clock: Arc::new(FixedClock(milliseconds)),
        }
    }
}
struct FixedClock(u64);
impl Clock for FixedClock {
    fn elapsed_ms(&self) -> u64 {
        self.0
    }
}

impl Default for RuntimeDependencies {
    fn default() -> Self {
        Self {
            clock: Arc::new(MonotonicClock(clock::os::now())),
        }
    }
}

struct MonotonicClock(Instant);
impl Clock for MonotonicClock {
    fn elapsed_ms(&self) -> u64 {
        nessa_timer::clock::os::now()
            .saturating_duration_since(self.0)
            .as_millis()
            .min(u64::MAX as u128) as u64
    }
}
