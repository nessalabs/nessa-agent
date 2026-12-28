//! Executable clock adapters. Authentication/cache wall time and socket elapsed time
//! have separate ports and separate meanings. `ThreadPause` waits between
//! retries of a busy held-file range and returns when that wait has ended.
use nessa_auth_ports::application::ports::Clock as WallClock;
use nessa_protocol::clock::Clock;
use std::time::{Instant, UNIX_EPOCH};
pub(super) struct SystemClock;
impl WallClock for SystemClock {
    fn unix_milliseconds(&self) -> u64 {
        nessa_timer::clock::wall_now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| {
                u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
            })
    }
}
pub(super) struct MonotonicClock(Instant);
impl MonotonicClock {
    pub(super) fn new() -> Self {
        Self(nessa_timer::clock::os::now())
    }
}
impl Clock for MonotonicClock {
    fn elapsed_ms(&self) -> u64 {
        nessa_timer::clock::os::now()
            .saturating_duration_since(self.0)
            .as_millis()
            .min(u64::MAX as u128) as u64
    }
}
pub(super) use crate::retained::ThreadPause;
