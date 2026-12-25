use std::{sync::Arc, time::Duration};

use async_trait::async_trait;

use super::{
    store::{Scheduled, StoreProblem, Taking},
    workflows::Workflows,
};
use crate::domain::{
    gaps::gaps,
    schedule::{Came, Off},
    workflow::Starts,
    Owner,
};

const ASK_AGAIN: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoTime {
    NotATime,
    TooOften,
}

#[async_trait]
pub trait Times: Send + Sync {
    fn now(&self) -> u64;
    fn next(&self, starts: &Starts, after: u64) -> Result<Option<u64>, NoTime>;
    fn set(&self, what: &Scheduled, at: Option<u64>);
    async fn due(&self) -> Scheduled;
}

#[async_trait]
pub trait Makers: Send + Sync {
    async fn may_start(&self, owner: &Owner, maker: &str) -> Result<bool, StoreProblem>;
    async fn may_ask_in(
        &self,
        owner: &Owner,
        maker: &str,
        session: &str,
    ) -> Result<bool, StoreProblem>;
}

impl Workflows {
    pub async fn keep_time(self: &Arc<Self>) {
        loop {
            match self.store.armed().await {
                Ok(armed) => {
                    for (what, at) in armed {
                        self.times.set(&what, Some(at));
                    }
                    break;
                }
                Err(problem) => {
                    tracing::warn!(?problem, "the workflows' schedules are read again");
                    nessa_timer::clock::sleep(ASK_AGAIN).await;
                }
            }
        }
        loop {
            let what = self.times.due().await;
            if let Err(problem) = self.came_due(&what).await {
                tracing::warn!(?problem, "a workflow that is due is asked about again");
                let again = u64::try_from(ASK_AGAIN.as_millis()).unwrap_or(u64::MAX);
                let again = self.times.now().saturating_add(again);
                self.times.set(&what, Some(again));
            }
        }
    }

    pub(super) async fn arm(&self, what: &Scheduled) {
        let _one_at_a_time = self.arming.lock().await;
        match self.store.workflow(&what.owner, &what.workflow).await {
            Ok(kept) => {
                let next = kept.and_then(|kept| kept.schedule.next());
                self.times.set(what, next);
            }
            Err(problem) => {
                tracing::warn!(?problem, "a workflow's next time is read again");
                self.times.set(what, Some(self.times.now()));
            }
        }
    }

    async fn came_due(self: &Arc<Self>, what: &Scheduled) -> Result<(), StoreProblem> {
        let Some(kept) = self.store.workflow(&what.owner, &what.workflow).await? else {
            return Ok(());
        };
        let now = self.times.now();
        let due = kept.schedule.next();
        let Some(due) = due.filter(|due| *due <= now) else {
            self.arm(what).await;
            return Ok(());
        };
        let may = self.makers.may_start(&what.owner, &kept.maker).await?;
        let refused = if !may {
            Some(Off::NotAllowed)
        } else {
            let unfinished = !gaps(&kept.workflow).is_empty();
            unfinished.then_some(Off::Unfinished)
        };
        let after = kept.workflow.starts();
        let after = after.and_then(|starts| self.times.next(starts, now).ok().flatten());
        let taking = Taking {
            revision: kept.revision,
            due,
            now,
            refused,
            after,
        };
        let (came, run) = self.store.take_due(what, taking).await?;
        if let Some(run) = run {
            self.tend(run);
        }
        if came != Came::Waits {
            self.arm(what).await;
        }
        Ok(())
    }
}
