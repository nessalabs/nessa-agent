//! One wall clock and one set of alarms on it, for whatever the gateway has
//! to do at a time of day. Setting and clearing cost O(log n) in the alarms
//! that are set.

use std::{
    hash::Hash,
    sync::Arc,
    time::{Duration, UNIX_EPOCH},
};

use async_trait::async_trait;
pub use keel_rt::Clock;
use keel_rt::Timestamp;
use keel_rt_schedule::Alarms;
use nessa_timer::clock;

pub fn now_ms() -> u64 {
    let since = clock::wall_now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| {
        u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
    })
}

pub struct WallClock;

#[async_trait]
impl Clock for WallClock {
    fn now(&self) -> Timestamp {
        Timestamp(now_ms())
    }

    async fn sleep(&self, duration: Duration) {
        clock::sleep(duration).await;
    }
}

pub struct WallAlarms<K> {
    clock: Arc<dyn Clock>,
    alarms: Alarms<K>,
}

impl<K: Clone + Eq + Hash + Ord> WallAlarms<K> {
    pub fn on(clock: Arc<dyn Clock>) -> Self {
        let alarms = Alarms::new(clock.clone());
        Self { clock, alarms }
    }

    pub fn on_the_wall_clock() -> Self {
        Self::on(Arc::new(WallClock))
    }

    pub fn now(&self) -> u64 {
        self.clock.now().as_millis()
    }

    pub fn set(&self, what: &K, at: Option<u64>) {
        match at {
            Some(at) => self.alarms.set(what.clone(), Timestamp(at)),
            None => {
                self.alarms.clear(what);
            }
        }
    }

    pub async fn due(&self) -> K {
        self.alarms.next().await.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn an_alarm_moved_to_the_past_is_due_and_a_cleared_one_is_not() {
        let alarms = WallAlarms::on_the_wall_clock();
        alarms.set(&"cleared", Some(0));
        alarms.set(&"cleared", None);
        alarms.set(&"moved", Some(alarms.now() + 3_600_000));
        alarms.set(&"moved", Some(1));
        assert_eq!(alarms.due().await, "moved");
    }
}
