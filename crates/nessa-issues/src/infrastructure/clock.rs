//! The wall clock, read through `nessa_timer::clock` (CODING_STANDARDS.md gate 9).
use crate::application::WallClock;
use std::time::UNIX_EPOCH;

pub struct SystemWallClock;

impl WallClock for SystemWallClock {
    fn now_millis(&self) -> i64 {
        nessa_timer::clock::wall_now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| {
                i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
            })
    }
}
