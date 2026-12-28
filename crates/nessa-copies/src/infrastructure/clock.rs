use crate::application::CopyClock;
use nessa_timer::clock::wall_now;
use std::time::UNIX_EPOCH;

pub struct WallClock;

impl CopyClock for WallClock {
    fn now_ms(&self) -> u64 {
        wall_now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .and_then(|since| u64::try_from(since.as_millis()).ok())
            .unwrap_or_default()
    }
}
