use std::{sync::Arc, time::Duration};

use async_trait::async_trait;
use keel_rt::Timestamp;
use keel_rt_schedule::When;
use nessa_alarms::{Clock, WallAlarms};
use nessa_workflows::{
    application::{NoTime, Scheduled, Times},
    domain::workflow::Starts,
};

const LEAST_BETWEEN: Duration = Duration::from_secs(5 * 60);
const LOOKED_AT: usize = 300;

pub struct KeelTimes(WallAlarms<Scheduled>);

impl KeelTimes {
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self(WallAlarms::on(clock))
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
        self.0.now()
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
        self.0.set(what, at);
    }

    async fn due(&self) -> Scheduled {
        self.0.due().await
    }
}
