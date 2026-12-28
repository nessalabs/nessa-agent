//! Platform clock adapters supplied at the foreign composition entry point.
use nessa_auth_ports::application::ports::Clock as WallClock;
use nessa_protocol::clock::Clock;
use std::time::{Instant, UNIX_EPOCH};
pub(crate) struct Wall;
impl WallClock for Wall {
    fn unix_milliseconds(&self) -> u64 {
        nessa_timer::clock::wall_now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |value| {
                u64::try_from(value.as_millis()).unwrap_or(u64::MAX)
            })
    }
}
pub(crate) struct Monotonic(Instant);
impl Monotonic {
    pub(crate) fn new() -> Self {
        Self(nessa_timer::clock::os::now())
    }
}
impl Clock for Monotonic {
    fn elapsed_ms(&self) -> u64 {
        u64::try_from(
            nessa_timer::clock::os::now()
                .saturating_duration_since(self.0)
                .as_millis(),
        )
        .unwrap_or(u64::MAX)
    }
}
