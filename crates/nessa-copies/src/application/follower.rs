use super::both_sides::PAGE;
use super::door::Door;
use super::halt::{Halt, Waiting};
use super::lock_again::Listed;
use super::paging::{Pages, MOST_COPY_PAGES};
use super::sealing::new_id;
use super::CopyPorts;
use crate::domain::{AccountStanding, By, Cause, CopyNote, FactsChange, Item, Place, SignedIn};
use nessa_copies_core::artifact::{CopyStep, There, Trouble};
use nessa_copies_core::standing::StandingStep;
use nessa_copies_core::waits::Waits;
use std::collections::HashMap;
use std::sync::{Mutex as StdMutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::sync::Notify;

const LOOK_AGAIN: Duration = Duration::from_secs(10 * 60);
const COMPARE_AGAIN_MS: u64 = 6 * 60 * 60 * 1000;
const MOST_STANDING_STEPS: usize = 8;
const MOST_FAILED_IN_A_ROW: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Rest(Duration),
    Later(Duration),
    Wait(Duration),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Round {
    Done,
    SomeLeft,
}

#[derive(Default)]
pub(super) struct Memory {
    waiting: Option<Waiting>,
    waits: Waits,
    compared: Option<(String, u64, u64)>,
    start_after: Option<String>,
    pub(super) step_failed: Option<(String, u64)>,
    pub(super) signed_out: Vec<(String, CopyNote)>,
    pub(super) listed: Option<Listed>,
}

#[derive(Default)]
struct Tally {
    some_left: bool,
    went_well: bool,
    failed_in_a_row: usize,
    held_up: Option<Halt>,
}

impl Tally {
    fn count(&mut self, done: Result<(), Halt>) -> Result<(), Halt> {
        match done {
            Ok(()) => {
                self.went_well = true;
                self.failed_in_a_row = 0;
            }
            Err(Halt::Again) => self.some_left = true,
            Err(halt) if halt.may_be_one_artifact() => {
                self.held_up = Some(halt);
                self.failed_in_a_row += 1;
                if self.failed_in_a_row == MOST_FAILED_IN_A_ROW {
                    return Err(halt);
                }
            }
            Err(halt) => return Err(halt),
        }
        Ok(())
    }

    fn round(self) -> Result<Round, Halt> {
        match self.held_up {
            Some(halt) if !self.went_well => Err(halt),
            None if !self.some_left => Ok(Round::Done),
            _ => Ok(Round::SomeLeft),
        }
    }
}

pub struct Copies {
    pub(super) ports: CopyPorts,
    pub(super) door: Door,
    changed: Notify,
    wake: Notify,
    memory: StdMutex<Memory>,
}

impl Copies {
    pub fn new(ports: CopyPorts) -> Self {
        Self {
            ports,
            door: Door::new(),
            changed: Notify::new(),
            wake: Notify::new(),
            memory: StdMutex::default(),
        }
    }

    pub async fn run(&self) {
        loop {
            match self.work().await {
                Turn::Rest(rest) | Turn::Later(rest) => {
                    tokio::select! {
                        () = self.changed.notified() => {}
                        () = self.wake.notified() => {}
                        () = nessa_timer::clock::sleep(rest) => {}
                    }
                }
                Turn::Wait(wait) => {
                    tokio::select! {
                        () = self.wake.notified() => {}
                        () = nessa_timer::clock::sleep(wait) => {}
                    }
                }
            }
        }
    }

    pub fn artifacts_changed(&self) {
        self.changed.notify_one();
    }

    pub fn look_now(&self) {
        self.wake();
    }

    pub fn sign_in_changed(&self) {
        self.memory().listed = None;
        self.door.open();
        self.wake();
    }

    pub(super) fn wake(&self) {
        self.wake.notify_one();
    }

    pub(super) fn memory(&self) -> MutexGuard<'_, Memory> {
        self.memory.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn waiting(&self) -> Option<Waiting> {
        self.memory().waiting
    }

    pub async fn work(&self) -> Turn {
        let done = self.door.until_interrupted(self.round()).await;
        let mut memory = self.memory();
        memory.waiting = match done {
            Err(Halt::Interrupted | Halt::Moved) => memory.waiting,
            Err(Halt::Wait { on, .. }) => Some(on),
            _ => None,
        };
        match done {
            Ok(Round::Done) => {
                memory.waits.went_well();
                Turn::Rest(LOOK_AGAIN)
            }
            Ok(Round::SomeLeft) => Turn::Later(memory.waits.failed()),
            Err(Halt::Leaving) => Turn::Rest(LOOK_AGAIN),
            Err(Halt::Interrupted | Halt::Moved) => Turn::Rest(Duration::ZERO),
            Err(Halt::Wait { at_least, .. }) => Turn::Wait(memory.waits.failed().max(at_least)),
            Err(Halt::Again | Halt::Full | Halt::CopiesStopped | Halt::Artifact(_)) => {
                Turn::Wait(memory.waits.failed())
            }
        }
    }

    async fn round(&self) -> Result<Round, Halt> {
        self.write_sign_outs().await?;
        let signed_in = self.ports.signed_in().await?;
        let mine = signed_in.as_ref().map(|one| one.account.as_str());
        for standing in self.ports.store.standings().await? {
            if mine != Some(standing.account.as_str()) {
                let cause = if mine.is_some() {
                    Cause::OtherAccount
                } else {
                    Cause::NotSignedIn
                };
                self.leave_other_account(&standing, cause).await?;
            }
        }
        let Some(signed_in) = signed_in else {
            return Ok(Round::Done);
        };
        for _ in 0..MOST_STANDING_STEPS {
            let standing = self.standing_of(&signed_in.account).await?;
            match standing.standing.next(true, self.now_ms()) {
                StandingStep::Rest => return Ok(Round::Done),
                StandingStep::Follow { run } => {
                    match self.follow(&signed_in, &standing, run).await {
                        Err(Halt::CopiesStopped) => {
                            self.run_was_refused(&signed_in, &standing).await?;
                        }
                        done => return done,
                    }
                }
                step => {
                    let turn = self.door.turn().await;
                    self.stand(&turn, &signed_in, &standing, step).await?;
                }
            }
        }
        Err(Halt::Again)
    }

    async fn leave_other_account(
        &self,
        standing: &AccountStanding,
        cause: Cause,
    ) -> Result<(), Halt> {
        if standing.standing.next(false, self.now_ms()) != StandingStep::BecomeOwed {
            return Ok(());
        }
        let Some(owed) = standing.standing.turned_off() else {
            return Ok(());
        };
        let note = self.note(By::Gateway, cause);
        self.change(standing, owed, FactsChange::Keep, note, None)
            .await?;
        Ok(())
    }

    pub(super) fn now_ms(&self) -> u64 {
        self.ports.clock.now_ms()
    }

    pub(super) fn note(&self, by: By, cause: Cause) -> CopyNote {
        CopyNote {
            by,
            cause,
            at_ms: self.now_ms(),
        }
    }

    pub(super) fn request_id(&self) -> Result<String, Halt> {
        Ok(new_id(&*self.ports.entropy, "request_")?)
    }

    pub(super) fn place(signed_in: &SignedIn, artifact: &str) -> Place {
        Place {
            owner: signed_in.account.clone(),
            gateway: signed_in.gateway.clone(),
            artifact: artifact.to_owned(),
        }
    }

    async fn follow(
        &self,
        signed_in: &SignedIn,
        standing: &AccountStanding,
        run: u64,
    ) -> Result<Round, Halt> {
        if self.should_compare(&standing.account, run) {
            let _turn = self.door.turn().await;
            self.compare(signed_in, run).await?;
            self.memory().compared = Some((standing.account.clone(), run, self.now_ms()));
        }
        let mut tally = Tally::default();
        let first = self.memory().start_after.clone();
        self.catch_up(
            signed_in,
            standing,
            run,
            (first.as_deref(), None),
            &mut tally,
        )
        .await?;
        if first.is_some() {
            self.catch_up(
                signed_in,
                standing,
                run,
                (None, first.as_deref()),
                &mut tally,
            )
            .await?;
        }
        self.memory().start_after = None;
        tally.round()
    }

    async fn catch_up(
        &self,
        signed_in: &SignedIn,
        standing: &AccountStanding,
        run: u64,
        (after, last): (Option<&str>, Option<&str>),
        tally: &mut Tally,
    ) -> Result<(), Halt> {
        let mut after = after.map(str::to_owned);
        loop {
            let page = self
                .both_sides::<Halt>(standing, after.as_deref(), last)
                .await?;
            for (artifact, one) in page.sides {
                let item = one.item.unwrap_or_else(|| Item::new(&artifact));
                if item.next(one.change) == CopyStep::Rest {
                    continue;
                }
                let done = self.one(signed_in, standing, run, &artifact).await;
                if let Err(halt) = tally.count(done) {
                    self.memory().start_after = Some(artifact);
                    return Err(halt);
                }
            }
            if page.next.is_none() {
                return Ok(());
            }
            after = page.next;
        }
    }

    async fn one(
        &self,
        signed_in: &SignedIn,
        standing: &AccountStanding,
        run: u64,
        artifact: &str,
    ) -> Result<(), Halt> {
        let _turn = self.door.turn().await;
        let change = self
            .ports
            .source
            .change_of(&standing.person, artifact)
            .await?;
        let item = self.ports.store.item(&standing.account, artifact).await?;
        let wanted = item.wanted(change);
        let done = match item.next(change) {
            CopyStep::Rest => return Ok(()),
            CopyStep::Remove => self.remove(signed_in, run, &item).await,
            CopyStep::Save { trust_cloud } => {
                self.send(signed_in, standing, run, &item, trust_cloud)
                    .await
            }
        };
        let trouble = match (done, wanted) {
            (Err(Halt::Artifact(cause)), Some(change)) => (Trouble::Failed { change }, cause),
            (Err(Halt::Full), Some(change)) => (Trouble::Full { change }, "limit_reached"),
            (Err(halt @ (Halt::Artifact(_) | Halt::Full | Halt::Wait { .. })), None) => {
                let trouble = (Trouble::NotRemoved, halt.cause());
                let recorded = self
                    .troubled(&standing.account, run, artifact, trouble)
                    .await;
                if let Err(unwritten) = recorded {
                    tracing::warn!(
                        ?unwritten,
                        ?halt,
                        "cloud copies: a failure was not recorded"
                    );
                }
                return Err(match halt {
                    Halt::Wait { .. } => halt,
                    _ => Halt::Again,
                });
            }
            (done, _) => return done,
        };
        self.troubled(&standing.account, run, artifact, trouble)
            .await
    }

    pub(super) async fn troubled(
        &self,
        account: &str,
        run: u64,
        artifact: &str,
        (trouble, cause): (Trouble, &'static str),
    ) -> Result<(), Halt> {
        let item = self.ports.store.item(account, artifact).await?;
        let is_new = item.fact.trouble != Some(trouble);
        let note = is_new.then(|| self.note(By::Gateway, Cause::Refused(cause)));
        let item = Item {
            fact: item.fact.troubled(trouble),
            ..item
        };
        self.ports
            .store
            .write_item(account, run, &item, None, note)
            .await?;
        Ok(())
    }

    fn should_compare(&self, account: &str, run: u64) -> bool {
        let now = self.now_ms();
        !self.memory().compared.as_ref().is_some_and(|last| {
            last.0 == account
                && last.1 == run
                && now
                    .checked_sub(last.2)
                    .is_some_and(|age| age < COMPARE_AGAIN_MS)
        })
    }

    async fn compare(&self, signed_in: &SignedIn, run: u64) -> Result<(), Halt> {
        if self.open_run(signed_in).await? != Some(run) {
            return Err(Halt::CopiesStopped);
        }
        let whole = |problem| Halt::from(problem).whole_computer();
        let mut in_cloud: HashMap<String, u64> = HashMap::new();
        let mut pages = Pages::at_most(MOST_COPY_PAGES);
        loop {
            let page = self
                .ports
                .service
                .copies(signed_in, Some(&signed_in.gateway), pages.after())
                .await
                .map_err(whole)?;
            in_cloud.extend(
                page.items
                    .into_iter()
                    .filter(|one| one.gateway == signed_in.gateway)
                    .map(|one| (one.artifact, one.revision)),
            );
            if !pages.has_more(page.next).map_err(whole)? {
                break;
            }
        }
        let store = &self.ports.store;
        let seen = store
            .newest_seen(&signed_in.account, &signed_in.gateway)
            .await?;
        let mut after: Option<String> = None;
        loop {
            let account = &signed_in.account;
            let items = store.items(account, after.as_deref(), PAGE).await?;
            let last = items.last().filter(|_| items.len() >= PAGE);
            after = last.map(|item| item.artifact.clone());
            for item in items {
                let newest = seen.get(&item.artifact).copied().unwrap_or_default();
                let there = in_cloud.remove(&item.artifact);
                let fact = item
                    .fact
                    .compared(there.is_some_and(|revision| revision >= newest));
                if fact != item.fact {
                    let item = Item { fact, ..item };
                    self.keep(account, run, &item).await?;
                }
            }
            if after.is_none() {
                break;
            }
        }
        for artifact in in_cloud.into_keys() {
            let mut item = Item::new(&artifact);
            item.fact.there = There::Maybe;
            self.keep(&signed_in.account, run, &item).await?;
        }
        Ok(())
    }

    pub(super) async fn keep(&self, account: &str, run: u64, item: &Item) -> Result<(), Halt> {
        self.ports
            .store
            .write_item(account, run, item, None, None)
            .await?;
        Ok(())
    }
}
