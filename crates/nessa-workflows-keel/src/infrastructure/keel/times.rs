use std::{sync::Arc, time::Duration};

use async_trait::async_trait;
use keel_rt::{Clock, Timestamp};
use keel_rt_schedule::{Alarms, When};
use nessa_timer::clock;

use crate::infrastructure::sql::now_ms;
use nessa_workflows::{
    application::{NoTime, Scheduled, Times},
    domain::workflow::Starts,
};

const LEAST_BETWEEN: Duration = Duration::from_secs(5 * 60);
const LOOKED_AT: usize = 300;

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

pub struct KeelTimes {
    clock: Arc<dyn Clock>,
    alarms: Alarms<Scheduled>,
}

impl KeelTimes {
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        let alarms = Alarms::new(clock.clone());
        Self { clock, alarms }
    }
}

fn too_often(cron: &str, after: Timestamp) -> bool {
    let Ok(when) = When::cron(cron, "UTC") else {
        return false;
    };
    let mut before = when.next_after(after);
    for _ in 0..LOOKED_AT {
        let Some(from) = before else {
            return false;
        };
        let next = when.next_after(from);
        if next.is_some_and(|next| next.saturating_duration_since(from) < LEAST_BETWEEN) {
            return true;
        }
        before = next;
    }
    false
}

#[async_trait]
impl Times for KeelTimes {
    fn now(&self) -> u64 {
        self.clock.now().as_millis()
    }

    fn next(&self, starts: &Starts, after: u64) -> Result<Option<u64>, NoTime> {
        let after = Timestamp(after);
        let next = match starts {
            Starts::At(at) => When::at(Timestamp(*at)).next_after(after),
            Starts::Every { cron, zone } => {
                let when = When::cron(cron, zone).map_err(|_| NoTime::NotATime)?;
                if too_often(cron, after) {
                    return Err(NoTime::TooOften);
                }
                Some(when.next_after(after).ok_or(NoTime::NotATime)?)
            }
        };
        Ok(next.map(Timestamp::as_millis))
    }

    fn set(&self, what: &Scheduled, at: Option<u64>) {
        match at {
            Some(at) => self.alarms.set(what.clone(), Timestamp(at)),
            None => {
                self.alarms.clear(what);
            }
        }
    }

    async fn due(&self) -> Scheduled {
        self.alarms.next().await.0
    }
}
