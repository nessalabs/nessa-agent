use super::halt::{Halt, Waiting};
use super::sealing::new_id;
use super::{CopyPorts, ItemsAfter};
use crate::domain::{AccountStanding, By, Cause, CopyNote, FactsChange, Item, Place, SignedIn};
use nessa_copies_core::artifact::{CopyStep, There, Trouble};
use nessa_copies_core::standing::StandingStep;
use nessa_copies_core::waits::Waits;
use std::collections::{BTreeMap, HashSet};
use std::future::Future;
use std::sync::{Mutex as StdMutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::sync::{watch, Mutex, Notify};

pub(super) const PAGE: usize = 200;
const LOOK_AGAIN: Duration = Duration::from_secs(10 * 60);
const COMPARE_AGAIN_MS: u64 = 6 * 60 * 60 * 1000;
const MOST_STANDING_STEPS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Rest(Duration),
    Wait(Duration),
}

#[derive(Default)]
struct Memory {
    waiting: Option<Waiting>,
    waits: Waits,
    compared: Option<(String, u64, u64)>,
}

pub struct Copies {
    pub(super) ports: CopyPorts,
    pub(super) turn: Mutex<()>,
    leaving: watch::Sender<u64>,
    changed: Notify,
    wake: Notify,
    memory: StdMutex<Memory>,
}

impl Copies {
    pub fn new(ports: CopyPorts) -> Self {
        Self {
            ports,
            turn: Mutex::new(()),
            leaving: watch::Sender::new(0),
            changed: Notify::new(),
            wake: Notify::new(),
            memory: StdMutex::default(),
        }
    }

    pub async fn run(&self) {
        loop {
            match self.work().await {
                Turn::Rest(rest) => {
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

    pub fn sign_in_changed(&self) {
        self.interrupt();
        self.wake.notify_one();
    }

    pub(super) fn wake(&self) {
        self.wake.notify_one();
    }

    pub(super) fn interrupt(&self) {
        self.leaving.send_modify(|times| *times += 1);
    }

    pub(super) async fn until_interrupted<T>(
        &self,
        work: impl Future<Output = Result<T, Halt>>,
    ) -> Result<T, Halt> {
        let mut leaving = self.leaving.subscribe();
        tokio::select! {
            biased;
            _ = leaving.changed() => Err(Halt::Interrupted),
            done = work => done,
        }
    }

    fn memory(&self) -> MutexGuard<'_, Memory> {
        self.memory.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn waiting(&self) -> Option<Waiting> {
        self.memory().waiting
    }

    pub async fn work(&self) -> Turn {
        let done = self.until_interrupted(self.round()).await;
        let mut memory = self.memory();
        match done {
            Ok(()) => {
                memory.waiting = None;
                memory.waits.went_well();
                Turn::Rest(LOOK_AGAIN)
            }
            Err(Halt::Interrupted | Halt::Moved) => Turn::Rest(Duration::ZERO),
            Err(Halt::Wait { on, at_least }) => {
                memory.waiting = Some(on);
                Turn::Wait(memory.waits.failed().max(at_least))
            }
            Err(Halt::Again | Halt::Full | Halt::CopiesStopped | Halt::Artifact(_)) => {
                memory.waiting = None;
                Turn::Wait(memory.waits.failed())
            }
        }
    }

    async fn round(&self) -> Result<(), Halt> {
        let signed_in = self.ports.sign_ins.current().await?;
        let mine = signed_in.as_ref().map(|one| one.account.as_str());
        for standing in self.ports.store.standings().await? {
            if mine != Some(standing.account.as_str()) {
                self.leave_other_account(&standing).await?;
            }
        }
        let Some(signed_in) = signed_in else {
            return Ok(());
        };
        for _ in 0..MOST_STANDING_STEPS {
            let standing = self.standing_of(&signed_in.account).await?;
            match standing.standing.next(true, self.now_ms()) {
                StandingStep::Rest => return Ok(()),
                StandingStep::Follow { run } => {
                    match self.follow(&signed_in, &standing, run).await {
                        Err(Halt::CopiesStopped) => {
                            self.run_was_refused(&signed_in, &standing).await?;
                        }
                        done => return done,
                    }
                }
                step => self.stand(&signed_in, &standing, step).await?,
            }
        }
        Err(Halt::Again)
    }

    async fn leave_other_account(&self, standing: &AccountStanding) -> Result<(), Halt> {
        if standing.standing.next(false, self.now_ms()) != StandingStep::BecomeOwed {
            return Ok(());
        }
        let Some(owed) = standing.standing.turned_off() else {
            return Ok(());
        };
        let note = self.note(By::Gateway, Cause::OtherAccount);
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
    ) -> Result<(), Halt> {
        if self.should_compare(&standing.account, run) {
            let _turn = self.turn.lock().await;
            self.compare(signed_in, run).await?;
            self.memory().compared = Some((standing.account.clone(), run, self.now_ms()));
        }
        let mut again = false;
        let mut after: Option<String> = None;
        loop {
            let owned = self
                .ports
                .source
                .owned(&standing.person, after.as_deref(), PAGE)
                .await?;
            let last = owned.last().map(|one| one.artifact.clone());
            let through = last.filter(|_| owned.len() >= PAGE);
            let range = ItemsAfter {
                after: after.as_deref(),
                through: through.as_deref(),
            };
            let mut both: BTreeMap<String, (Option<u64>, Item)> = self
                .ports
                .store
                .items(&standing.account, range)
                .await?
                .into_iter()
                .map(|item| (item.artifact.clone(), (None, item)))
                .collect();
            for one in owned {
                both.entry(one.artifact)
                    .or_insert_with_key(|artifact| (None, Item::new(artifact)))
                    .0 = Some(one.change);
            }
            for (artifact, (change, item)) in both {
                if item.fact.next(item.wanted(change)) == CopyStep::Rest {
                    continue;
                }
                match self.one(signed_in, standing, run, &artifact).await {
                    Ok(()) => {}
                    Err(Halt::Again) => again = true,
                    Err(halt) => return Err(halt),
                }
            }
            if through.is_none() {
                break;
            }
            after = through;
        }
        if again {
            return Err(Halt::Again);
        }
        Ok(())
    }

    async fn one(
        &self,
        signed_in: &SignedIn,
        standing: &AccountStanding,
        run: u64,
        artifact: &str,
    ) -> Result<(), Halt> {
        let _turn = self.turn.lock().await;
        let change = self
            .ports
            .source
            .change_of(&standing.person, artifact)
            .await?;
        let item = self.ports.store.item(&standing.account, artifact).await?;
        let wanted = item.wanted(change);
        let done = match item.fact.next(wanted) {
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
            (Err(Halt::Artifact(_) | Halt::Full), None) => return Err(Halt::Again),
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
        let item = Item {
            fact: item.fact.troubled(trouble),
            ..item
        };
        let note = self.note(By::Gateway, Cause::Refused(cause));
        self.ports
            .store
            .write_item(account, run, &item, None, Some(note))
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
        let mut in_cloud = HashSet::new();
        let mut after: Option<String> = None;
        loop {
            let page = self
                .ports
                .service
                .copies(signed_in, Some(&signed_in.gateway), after.as_deref())
                .await
                .map_err(|problem| Halt::from(problem).whole_computer())?;
            in_cloud.extend(
                page.items
                    .into_iter()
                    .filter(|one| one.gateway == signed_in.gateway)
                    .map(|one| one.artifact),
            );
            if page.next.is_none() {
                break;
            }
            if page.next == after {
                return Err(Halt::wait(Waiting::Cloud));
            }
            after = page.next;
        }
        let everything = ItemsAfter {
            after: None,
            through: None,
        };
        let known = self
            .ports
            .store
            .items(&signed_in.account, everything)
            .await?;
        for item in known {
            let fact = item.fact.compared(in_cloud.remove(&item.artifact));
            if fact != item.fact {
                let item = Item { fact, ..item };
                self.keep(&signed_in.account, run, &item).await?;
            }
        }
        for artifact in in_cloud {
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
