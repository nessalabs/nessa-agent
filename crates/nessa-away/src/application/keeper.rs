use super::{
    aways::{now_ms, Aways, NESSA},
    steps::Hand,
    Cleared, ThreadStands,
};
use crate::domain::AwayError;
use futures_util::StreamExt;
use nessa_away_core::{Machine, Quiet, Seen, Step, Work};
use nessa_timer::again::contained;
use nessa_timer::clock;
use std::{sync::Arc, time::Duration};

const JUST_MADE: Duration = Duration::from_secs(2 * 60);
const NO_THREAD: &str = "no thread came to it";
const STEPS: usize = 8;
const AT_ONCE: usize = 4;
const PATIENT: u32 = 3;
const LONGEST_WAIT: Duration = Duration::from_secs(6 * 60 * 60);

pub(super) fn waits(failures: u32, first: Duration) -> Option<u64> {
    let later = failures.checked_sub(PATIENT)?;
    let wait = first.saturating_mul(1 << later.min(12)).min(LONGEST_WAIT);
    Some(u64::try_from(wait.as_millis()).unwrap_or(u64::MAX))
}

impl Aways {
    pub async fn keep_looking(self: Arc<Self>) {
        loop {
            self.look().await;
            clock::sleep(self.settings.look_every).await;
        }
    }

    pub async fn look(&self) {
        let list = match self.records.list() {
            Ok(list) => list,
            Err(error) => {
                tracing::warn!(%error, "the threads on other machines can't be read");
                return;
            }
        };
        for file in &list.unreadable {
            tracing::error!(
                file,
                "a thread's record can't be read; its machine may still run and cost money"
            );
        }
        futures_util::stream::iter(list.records)
            .for_each_concurrent(AT_ONCE, |record| async move {
                let thread = &record.thread;
                match contained(self.look_at(thread)).await {
                    Ok(Ok(_)) => {}
                    Ok(Err(error)) => {
                        tracing::warn!(%error, thread, "a thread's machine is looked at again later");
                    }
                    Err(crash) => {
                        tracing::error!(%crash, thread, "looking at a thread's machine crashed; it is looked at again later");
                    }
                }
            })
            .await;
    }

    fn put_off(&self, hand: &mut Hand) -> Result<(), AwayError> {
        let record = &mut hand.record;
        record.failures = record.failures.saturating_add(1);
        let first = self.settings.idle.max(self.settings.look_every);
        if let Some(wait) = waits(record.failures, first) {
            record.waits_until_ms = now_ms().saturating_add(wait);
        }
        self.records.save(record)
    }

    fn quiet(&self, used_at_ms: u64) -> Quiet {
        let since = Duration::from_millis(now_ms().saturating_sub(used_at_ms));
        if since >= self.settings.forgotten {
            Quiet::Forgotten
        } else if since >= self.settings.idle {
            Quiet::Idle
        } else {
            Quiet::Fresh
        }
    }

    async fn look_at(&self, thread: &str) -> Result<(), AwayError> {
        let lock = self.lock_of(thread);
        let Ok(_held) = lock.try_lock() else {
            return Ok(());
        };
        let Some(mut record) = self.records.read(thread)? else {
            return Ok(());
        };
        if !record.site.is_kept() {
            return self.take_back(&mut record, NO_THREAD, NESSA).await;
        }
        let Some(threads) = self.threads.get() else {
            return Ok(());
        };
        let age = Duration::from_millis(now_ms().saturating_sub(record.made_at_ms));
        let stands = match threads.stands(thread).await? {
            ThreadStands::NeverMade if age < JUST_MADE => return Ok(()),
            ThreadStands::NeverMade if record.is_unused() => {
                return self.take_back(&mut record, NO_THREAD, NESSA).await;
            }
            ThreadStands::NeverMade | ThreadStands::Deleting => ThreadStands::Deleted,
            ThreadStands::BeingMade | ThreadStands::Moves => return Ok(()),
            stands => stands,
        };
        let mut hand = Hand::new(record, NESSA);
        let mut failed = None;
        for _ in 0..STEPS {
            let seen = Seen {
                turn: false,
                done: stands != ThreadStands::Open,
                quiet: self.quiet(hand.record.used_at_ms),
                waits: now_ms() < hand.record.waits_until_ms,
                machine: self.stands(&hand).await?,
            };
            let step = hand.record.away.next(seen);
            if step == Step::Rest {
                break;
            }
            match self.perform(&mut hand, step).await {
                Ok(_) if step == Step::StopMachine => break,
                Ok(_) => {}
                Err(error) if step == Step::StopMachine || failed.is_some() => return Err(error),
                Err(error) => {
                    self.put_off(&mut hand)?;
                    if now_ms() >= hand.record.waits_until_ms {
                        return Err(error);
                    }
                    failed = Some(error);
                }
            }
        }
        if let Some(error) = failed {
            return Err(error);
        }
        let away = hand.record.away;
        if stands == ThreadStands::Deleted
            && away.work() == Work::Home
            && away.machine() != Machine::Held
        {
            return self.forget(&hand).await;
        }
        Ok(())
    }

    async fn forget(&self, hand: &Hand) -> Result<(), AwayError> {
        let record = &hand.record;
        let removed = self
            .worktrees
            .remove_when_saved(&record.project, &record.folder)
            .await?;
        let cause = match removed {
            Cleared::Gone => "the thread was deleted".to_owned(),
            Cleared::Stays(work) => format!(
                "the thread was deleted; {}; it is at {}",
                work.why(),
                record.folder.display()
            ),
        };
        self.records.remove(&record.thread)?;
        self.note(Some(record), record, "forgotten", &cause, None, NESSA)
    }
}
