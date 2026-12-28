use super::{
    locks::Locks,
    steps::{Hand, Steps},
    AskForSignIn, AsksFor, AwayAudit, AwayRecords, Files, Machines, SignIns, Threads, Told,
    Worktrees,
};
use crate::domain::{
    branch_of, AwayError, AwayEvent, AwayMachine, AwayRecord, KnownMachine, Placed,
};
use nessa_agent_domain::agent_execution::executions::ExecutionOutcome;
use nessa_away_core::{has_room, Away, Quiet, Seen, Site, SiteEvent, Step, Work};
use nessa_timer::clock;
use std::{
    path::PathBuf,
    sync::{Arc, OnceLock},
    time::{Duration, UNIX_EPOCH},
};
use tokio::sync::{watch, Mutex};

#[derive(Clone, Debug)]
pub struct AwaySettings {
    pub root: PathBuf,
    pub most: usize,
    pub idle: Duration,
    pub forgotten: Duration,
    pub look_every: Duration,
    pub read_every: Duration,
    pub try_again: Duration,
}

impl AwaySettings {
    pub fn new(root: PathBuf, most: usize) -> Self {
        Self {
            root,
            most,
            idle: Duration::from_secs(5 * 60),
            forgotten: Duration::from_secs(24 * 60 * 60),
            look_every: Duration::from_secs(30),
            read_every: Duration::from_secs(1),
            try_again: Duration::from_secs(5),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    New,
    Machine(String),
}

#[derive(Clone, Debug)]
pub struct Ask {
    pub thread: String,
    pub place: Place,
    pub folder: Option<PathBuf>,
    pub agent: String,
    pub who: String,
}

#[derive(Clone, Debug)]
pub struct Turn {
    pub thread: String,
    pub execution: String,
    pub text: String,
    pub agent: String,
    pub model: String,
    pub mode: String,
}

pub struct Aways {
    pub(super) machines: Arc<dyn Machines>,
    pub(super) sign_ins: Arc<dyn SignIns>,
    pub(super) files: Arc<dyn Files>,
    pub(super) worktrees: Arc<dyn Worktrees>,
    pub(super) records: Arc<dyn AwayRecords>,
    pub(super) audit: Arc<dyn AwayAudit>,
    pub(super) threads: OnceLock<Arc<dyn Threads>>,
    pub(super) settings: AwaySettings,
    locks: Locks,
    slots: Mutex<()>,
}

pub(super) const NESSA: &str = "nessa";
pub(super) const TRIES: u32 = 3;

pub(super) fn now_ms() -> u64 {
    clock::wall_now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|since| u64::try_from(since.as_millis()).ok())
        .unwrap_or(0)
}

impl Aways {
    pub fn new(
        machines: Arc<dyn Machines>,
        sign_ins: Arc<dyn SignIns>,
        files: Arc<dyn Files>,
        worktrees: Arc<dyn Worktrees>,
        records: Arc<dyn AwayRecords>,
        audit: Arc<dyn AwayAudit>,
        settings: AwaySettings,
    ) -> Self {
        Self {
            machines,
            sign_ins,
            files,
            worktrees,
            records,
            audit,
            threads: OnceLock::new(),
            settings,
            locks: Locks::default(),
            slots: Mutex::default(),
        }
    }

    pub fn bind_threads(&self, threads: Arc<dyn Threads>) {
        let _ = self.threads.set(threads);
    }

    pub(super) fn lock_of(&self, thread: &str) -> Arc<Mutex<()>> {
        self.locks.of(thread)
    }

    pub fn placed(&self, thread: &str) -> Result<Option<Placed>, AwayError> {
        self.records
            .read(thread)?
            .map(|record| record.placed())
            .transpose()
    }

    pub async fn known(&self) -> Result<Vec<KnownMachine>, AwayError> {
        self.machines.known().await
    }

    pub(super) fn room(&self) -> Result<(), AwayError> {
        let list = self.records.list()?;
        let held = list.records.iter().filter(|one| one.counts()).count() + list.unreadable.len();
        if has_room(held, self.settings.most) {
            Ok(())
        } else {
            Err(AwayError::TooMany(self.settings.most))
        }
    }

    pub(super) async fn slot(&self) -> tokio::sync::MutexGuard<'_, ()> {
        self.slots.lock().await
    }

    pub async fn admit(&self, ask: Ask) -> Result<Placed, AwayError> {
        let lock = self.lock_of(&ask.thread);
        let _held = lock.lock().await;
        if let Some(mut record) = self.records.read(&ask.thread)? {
            if record.site == Site::Ready {
                record.made_at_ms = now_ms();
                self.records.save(&record)?;
                return record.placed();
            }
            let cause = "it was only half made";
            self.take_back(&mut record, cause, &ask.who).await?;
        }
        let (away, id) = match &ask.place {
            Place::New => (
                Away::on_a_machine_of_its_own(),
                uuid::Uuid::new_v4().to_string(),
            ),
            Place::Machine(id) => {
                let known = self.known().await?;
                if !known.iter().any(|machine| &machine.id == id) {
                    return Err(AwayError::UnknownPlace(known));
                }
                (Away::on_their_machine(), id.clone())
            }
        };
        self.sign_ins
            .is_there(&AskForSignIn {
                asks_for: AsksFor::Place,
                thread: ask.thread.clone(),
                machine: (ask.place != Place::New).then(|| id.clone()),
                made_for_it: ask.place == Place::New,
                agent: ask.agent.clone(),
                who: ask.who.clone(),
            })
            .await?;
        let folder = ask.folder.as_deref().ok_or(AwayError::NoProject)?;
        let project = self.worktrees.project(folder).await?;
        let _slot = self.slot().await;
        if ask.place == Place::New {
            self.room()?;
            self.machines.can_make().await?;
        }
        let now = now_ms();
        let mut record = AwayRecord {
            branch: branch_of(&ask.thread),
            folder: self.settings.root.join(&ask.thread),
            thread: ask.thread,
            project: project.root,
            within: project.within,
            made_by: ask.who.clone(),
            made_at_ms: now,
            used_at_ms: now,
            away,
            machine: AwayMachine { id, made: false },
            far: None,
            far_folder: 0,
            arrived: 0,
            notices: Vec::new(),
            running: None,
            spoken_in: None,
            trouble: None,
            failures: 0,
            waits_until_ms: 0,
            site: Site::Making,
        };
        let free = self
            .worktrees
            .is_free(&record.project, &record.folder, &record.branch)
            .await?;
        if !free {
            return Err(AwayError::Git(format!(
                "there is already a folder {} or a branch {}",
                record.folder.display(),
                record.branch
            )));
        }
        self.records.save(&record)?;
        let made = self
            .worktrees
            .make(&record.project, &record.folder, &record.branch)
            .await;
        record.made_at_ms = now_ms();
        let placed = made.and_then(|()| {
            self.moves_on(&mut record, SiteEvent::Made, "placed", "asked", &ask.who)
        });
        if let Err(error) = placed {
            let cause = error.to_string();
            if let Err(kept) = self.take_back(&mut record, &cause, &ask.who).await {
                tracing::warn!(%kept, thread = record.thread, "a thread's place was not cleaned up");
            }
            return Err(error);
        }
        record.placed()
    }

    fn moves_on(
        &self,
        record: &mut AwayRecord,
        event: SiteEvent,
        action: &'static str,
        cause: &str,
        who: &str,
    ) -> Result<(), AwayError> {
        let before = record.clone();
        record.site = before
            .site
            .after(event)
            .map_err(|_| AwayError::Record(format!("{action} can't follow {:?}", before.site)))?;
        self.records.save(record)?;
        self.note(Some(&before), record, action, cause, None, who)
    }

    pub(super) async fn take_back(
        &self,
        record: &mut AwayRecord,
        cause: &str,
        who: &str,
    ) -> Result<(), AwayError> {
        if record.site.is_kept() {
            self.moves_on(record, SiteEvent::TakenBack, "place_leaves", cause, who)?;
        }
        if record.site == Site::Leaving {
            self.worktrees
                .undo(&record.project, &record.folder, &record.branch)
                .await?;
            self.moves_on(record, SiteEvent::Cleared, "place_gone", cause, who)?;
        }
        Ok(())
    }

    pub async fn withdraw(&self, thread: &str) -> Result<(), AwayError> {
        let lock = self.lock_of(thread);
        let _held = lock.lock().await;
        let Some(mut record) = self.records.read(thread)? else {
            return Ok(());
        };
        if !record.is_unused() {
            return Ok(());
        }
        let who = record.made_by.clone();
        self.take_back(&mut record, "the thread was refused", &who)
            .await?;
        self.records.remove(thread)
    }

    pub async fn files_home(&self, thread: &str) -> Result<bool, AwayError> {
        let lock = self.lock_of(thread);
        let _held = lock.lock().await;
        let record = self.records.read(thread)?.ok_or(AwayError::NotPlaced)?;
        record.placed()?;
        let who = record.made_by.clone();
        let mut hand = Hand::new(record, &who);
        let mut tries = 0;
        while hand.record.away.work() != Work::Home {
            let seen = Seen {
                turn: false,
                done: false,
                quiet: Quiet::Fresh,
                waits: false,
                machine: self.stands(&hand).await?,
            };
            let step = hand.record.away.next(seen);
            match self.perform(&mut hand, step).await {
                Ok(_) => tries = 0,
                Err(AwayError::Lost(_)) if tries < TRIES => {
                    tries += 1;
                    clock::sleep(self.settings.try_again).await;
                }
                Err(AwayError::Files(why)) if hand.record.away.work() == Work::There => {
                    tracing::warn!(why, thread, "a thread goes on where its files are");
                    return Ok(false);
                }
                Err(error) => return Err(error),
            }
        }
        Ok(true)
    }

    pub async fn files_never_left(&self, chat: &str) -> Result<(), AwayError> {
        let lock = self.lock_of(chat);
        let _held = lock.lock().await;
        let record = self.records.read(chat)?.ok_or(AwayError::NotPlaced)?;
        let who = record.made_by.clone();
        let mut hand = Hand::new(record, &who);
        if hand.record.away.work() == Work::Home {
            return Ok(());
        }
        self.reopen(&mut hand, "the chat goes on here", None).await
    }

    pub async fn files_stay_there(&self, chat: &str) -> Result<(), AwayError> {
        let lock = self.lock_of(chat);
        let _held = lock.lock().await;
        let record = self.records.read(chat)?.ok_or(AwayError::NotPlaced)?;
        let who = record.made_by.clone();
        let mut hand = Hand::new(record, &who);
        if hand.record.away.work() != Work::Returning {
            return Ok(());
        }
        self.leave_there(&mut hand, "the chat goes on there").await
    }

    pub async fn turn(
        &self,
        turn: &Turn,
        told: &dyn Told,
        mut stop: watch::Receiver<bool>,
    ) -> Result<ExecutionOutcome, AwayError> {
        let lock = self.lock_of(&turn.thread);
        let _held = lock.lock().await;
        let mut record = self
            .records
            .read(&turn.thread)?
            .ok_or(AwayError::NotPlaced)?;
        record.placed()?;
        record.used_at_ms = now_ms();
        self.records.save(&record)?;
        let who = record.made_by.clone();
        let mut hand = Hand::new(record, &who);
        let mut steps = Steps::new(told, &turn.execution);
        let asked = self.sign_ins.is_there(&hand.asks_for(&turn.agent)).await;
        let mut ended = asked.err().map(Err);
        let mut tries = 0;
        loop {
            let seen = Seen {
                turn: ended.is_none() && !*stop.borrow(),
                done: false,
                quiet: Quiet::Fresh,
                waits: false,
                machine: match self.stands(&hand).await {
                    Ok(stands) => stands,
                    Err(error) if ended.is_some() => {
                        if hand.record.away.work() != Work::Home {
                            steps.still_there(&error);
                        }
                        break;
                    }
                    Err(error) => {
                        ended = Some(Err(error));
                        break;
                    }
                },
            };
            let step = hand.record.away.next(seen);
            match step {
                Step::RunTurn => {
                    ended = Some(self.run_there(&mut hand, turn, told, &mut stop).await);
                    continue;
                }
                Step::Rest | Step::StopMachine | Step::DeleteMachine => break,
                _ => {}
            }
            steps.begin(step);
            match self.perform(&mut hand, step).await {
                Ok(said) => {
                    tries = 0;
                    steps.done(step, said);
                }
                Err(AwayError::MachineGone) if tries < TRIES && hand.record.counts() => tries += 1,
                Err(AwayError::Lost(why)) if tries < TRIES => {
                    tries += 1;
                    tracing::warn!(why, thread = turn.thread, "a thread's step is tried again");
                    clock::sleep(self.settings.try_again).await;
                }
                Err(error) => {
                    steps.failed(step, &error);
                    if ended.is_none() && !*stop.borrow() {
                        ended = Some(Err(error));
                    } else {
                        steps.still_there(&error);
                    }
                    break;
                }
            }
        }
        if !*stop.borrow() {
            let notices = std::mem::take(&mut hand.record.notices);
            if !notices.is_empty() {
                steps.adds(&notices.join("\n"));
            }
        }
        hand.record.used_at_ms = now_ms();
        if let Err(error) = self.records.save(&hand.record) {
            tracing::warn!(%error, thread = turn.thread, "when a thread was last used is not saved");
        }
        if let Some(Err(error)) = &ended {
            tracing::warn!(%error, thread = turn.thread, "a turn on another machine failed");
        }
        ended.unwrap_or(Ok(ExecutionOutcome::Cancelled))
    }

    pub(super) fn note(
        &self,
        before: Option<&AwayRecord>,
        after: &AwayRecord,
        action: &'static str,
        cause: &str,
        failure: Option<&'static str>,
        who: &str,
    ) -> Result<(), AwayError> {
        self.audit.record(&AwayEvent {
            at_ms: now_ms(),
            thread: after.thread.clone(),
            machine: after.machine.id.clone(),
            action: action.into(),
            before: before.map_or_else(|| "none".into(), standing),
            after: standing(after),
            cause: cause.to_owned(),
            failure: failure.map(Into::into),
            initiator: who.to_owned(),
        })
    }
}

fn standing(record: &AwayRecord) -> String {
    format!(
        "place={:?}; files={:?}; machine={:?}; trips={}",
        record.site,
        record.away.work(),
        record.away.machine(),
        record.away.trips()
    )
}
