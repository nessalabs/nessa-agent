use std::fmt;
use std::future::Future;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use nessa_account_sign_in_core::SignInDoor;
use nessa_cloud_client::{CallMemory, DeviceToken};
use nessa_timer::clock;
use tokio::sync::{watch, Notify};

use super::{Session, Sessions, StoreProblem};
use crate::domain::DeviceKeys;

const MOST_READS: usize = 4;
const WORK_ENDS_WITHIN: Duration = Duration::from_secs(10);
const CANCELLED_WORK_ENDS_WITHIN: Duration = Duration::from_secs(2);

pub(crate) fn hold<Value>(held: &Mutex<Value>) -> MutexGuard<'_, Value> {
    held.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Clone, Debug)]
pub struct SignIn {
    pub session: Session,
    pub person: String,
    pub token: DeviceToken,
    pub keys: DeviceKeys,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Over {
    VaultLocked,
    SignedOut,
}

#[async_trait]
pub trait SignIns: Send + Sync {
    fn generation(&self) -> Option<u64>;

    async fn read(&self) -> Result<Option<(u64, SignIn)>, StoreProblem>;

    async fn keeps(&self, generation: u64, renewed: &DeviceToken) -> Result<(), StoreProblem>;

    fn refused(&self, generation: u64, token: &DeviceToken);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Here,
    Leaving,
    Over,
}

struct Opening {
    number: u64,
    generation: u64,
    sign_in: SignIn,
    token: Mutex<DeviceToken>,
    calls: CallMemory,
    stage: watch::Sender<Stage>,
}

struct Held {
    generation: u64,
    opening: Option<Arc<Opening>>,
}

#[derive(Default)]
struct State {
    changes: u64,
    door: SignInDoor,
    held: Option<Held>,
}

impl State {
    fn ends(&mut self) {
        self.door = self.door.forgets();
        if let Some(opening) = self.held.take().and_then(|held| held.opening) {
            opening.stage.send_replace(Stage::Over);
        }
    }
}

struct Entrance {
    sign_ins: Arc<dyn SignIns>,
    state: Mutex<State>,
    left: Notify,
    shuts: Notify,
}

pub struct SignedIn {
    entrance: Arc<Entrance>,
    changed: Notify,
    known: watch::Sender<u64>,
}

#[derive(Clone)]
pub struct Pass {
    entrance: Arc<Entrance>,
    opening: Arc<Opening>,
}

pub struct Holding(Pass);

impl Entrance {
    fn has(&self, opening: &Opening) -> Result<(), Over> {
        if self.sign_ins.generation() == Some(opening.generation) {
            Ok(())
        } else {
            Err(Over::VaultLocked)
        }
    }
}

impl Pass {
    #[must_use]
    pub fn number(&self) -> u64 {
        self.opening.number
    }

    #[must_use]
    pub fn session(&self) -> &Session {
        &self.opening.sign_in.session
    }

    #[must_use]
    pub fn person(&self) -> &str {
        &self.opening.sign_in.person
    }

    pub fn still(&self) -> Result<(), Over> {
        self.entrance.has(&self.opening)?;
        let door = hold(&self.entrance.state).door;
        if door.number() == Some(self.opening.number) {
            Ok(())
        } else {
            Err(Over::SignedOut)
        }
    }

    pub fn lasts(&self) -> Result<(), Over> {
        self.entrance.has(&self.opening)?;
        if *self.opening.stage.borrow() == Stage::Over {
            Err(Over::SignedOut)
        } else {
            Ok(())
        }
    }

    pub async fn leaves(&self) {
        let mut stage = self.opening.stage.subscribe();
        let _ = stage.wait_for(|stage| *stage != Stage::Here).await;
    }

    pub async fn is_over(&self) {
        let mut stage = self.opening.stage.subscribe();
        let _ = stage.wait_for(|stage| *stage == Stage::Over).await;
    }

    #[must_use]
    pub fn token(&self) -> DeviceToken {
        hold(&self.opening.token).clone()
    }

    #[must_use]
    pub fn keys(&self) -> &DeviceKeys {
        &self.opening.sign_in.keys
    }

    #[must_use]
    pub fn calls(&self) -> &CallMemory {
        &self.opening.calls
    }

    pub async fn keeps(&self, renewed: &DeviceToken) -> Result<(), StoreProblem> {
        let generation = self.opening.generation;
        self.entrance.sign_ins.keeps(generation, renewed).await?;
        *hold(&self.opening.token) = renewed.clone();
        Ok(())
    }

    pub fn is_refused(&self) {
        let sign_ins = &self.entrance.sign_ins;
        sign_ins.refused(self.opening.generation, &self.token());
    }

    pub fn holds(&self) -> Result<Arc<Holding>, Over> {
        self.entrance.has(&self.opening)?;
        let mut state = hold(&self.entrance.state);
        state.door = state
            .door
            .enters(self.opening.number)
            .ok_or(Over::SignedOut)?;
        Ok(Arc::new(Holding(self.clone())))
    }
}

impl fmt::Debug for Holding {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Holding")
            .field("number", &self.0.number())
            .field("session", self.0.session())
            .finish_non_exhaustive()
    }
}

impl Holding {
    #[must_use]
    pub fn pass(&self) -> &Pass {
        &self.0
    }

    #[must_use]
    pub fn generation(&self) -> u64 {
        self.0.opening.generation
    }

    #[must_use]
    pub fn keys(&self) -> &DeviceKeys {
        self.0.keys()
    }

    pub fn still(&self) -> Result<(), Over> {
        self.0.lasts()
    }

    pub fn may_go_on(&self) -> Result<(), Over> {
        self.0.still()
    }

    pub async fn while_it_lasts<Value>(
        &self,
        work: impl Future<Output = Value>,
    ) -> Result<Value, Over> {
        self.still()?;
        let done = tokio::select! {
            biased;
            () = self.0.is_over() => return Err(Over::SignedOut),
            done = work => done,
        };
        self.still()?;
        Ok(done)
    }
}

impl Drop for Holding {
    fn drop(&mut self) {
        let entrance = &self.0.entrance;
        {
            let mut state = hold(&entrance.state);
            state.door = state.door.leaves(self.0.opening.number);
        }
        entrance.left.notify_waiters();
    }
}

impl SignedIn {
    #[must_use]
    pub fn new(sign_ins: Arc<dyn SignIns>) -> Self {
        Self {
            entrance: Arc::new(Entrance {
                sign_ins,
                state: Mutex::default(),
                left: Notify::new(),
                shuts: Notify::new(),
            }),
            changed: Notify::new(),
            known: watch::Sender::default(),
        }
    }

    #[must_use]
    pub fn generation(&self) -> Option<u64> {
        self.entrance.sign_ins.generation()
    }

    pub fn changes(&self) {
        {
            let mut state = hold(&self.entrance.state);
            state.changes += 1;
            state.ends();
        }
        self.entrance.left.notify_waiters();
        self.changed.notify_one();
    }

    pub async fn ends(&self) {
        let over = {
            let mut state = hold(&self.entrance.state);
            state.door = state.door.shuts();
            let held = state.held.as_ref();
            held.and_then(|held| held.opening.clone())
        };
        self.entrance.shuts.notify_waiters();
        let Some(opening) = over else {
            return;
        };
        opening.stage.send_replace(Stage::Leaving);
        if clock::timeout(WORK_ENDS_WITHIN, self.nobody_holds())
            .await
            .is_err()
        {
            opening.stage.send_replace(Stage::Over);
            let _ = clock::timeout(CANCELLED_WORK_ENDS_WITHIN, self.nobody_holds()).await;
        }
    }

    async fn nobody_holds(&self) {
        loop {
            let left = self.entrance.left.notified();
            tokio::pin!(left);
            left.as_mut().enable();
            if !hold(&self.entrance.state).door.is_held() {
                return;
            }
            left.await;
        }
    }

    pub fn known_again(&self) -> watch::Receiver<u64> {
        self.known.subscribe()
    }

    pub async fn pass(&self) -> Result<Option<Pass>, StoreProblem> {
        for _ in 0..MOST_READS {
            let generation = self.generation().ok_or(StoreProblem::Locked)?;
            let shuts = self.entrance.shuts.notified();
            tokio::pin!(shuts);
            shuts.as_mut().enable();
            let changes = {
                let state = hold(&self.entrance.state);
                if state.door.is_shut() {
                    return Ok(None);
                }
                match &state.held {
                    Some(held) if held.generation == generation => {
                        return Ok(held.opening.as_ref().map(|one| self.pass_to(one)));
                    }
                    _ => state.changes,
                }
            };
            let read = tokio::select! {
                biased;
                () = shuts => return Ok(None),
                read = self.entrance.sign_ins.read() => read?,
            };
            self.knows(changes, generation, read)?;
        }
        Err(StoreProblem::Unavailable)
    }

    pub async fn hold_current(&self) -> Result<Option<Arc<Holding>>, StoreProblem> {
        let Some(pass) = self.pass().await? else {
            return Ok(None);
        };
        match pass.holds() {
            Ok(holding) => Ok(Some(holding)),
            Err(Over::VaultLocked) => Err(StoreProblem::Locked),
            Err(Over::SignedOut) => Ok(None),
        }
    }

    fn knows(
        &self,
        changes: u64,
        looked: u64,
        read: Option<(u64, SignIn)>,
    ) -> Result<(), StoreProblem> {
        {
            let mut state = hold(&self.entrance.state);
            if state.changes != changes || state.door.is_shut() {
                return Ok(());
            }
            let found = read.as_ref().map_or(looked, |(generation, _)| *generation);
            let held = state.held.as_ref();
            if held.is_some_and(|held| held.generation == found) {
                return Ok(());
            }
            state.ends();
            let (generation, opening) = match read {
                Some((generation, sign_in)) => {
                    state.door = state.door.opens().ok_or(StoreProblem::Unavailable)?;
                    let number = state.door.number().ok_or(StoreProblem::Unavailable)?;
                    let opening = Opening {
                        number,
                        generation,
                        token: Mutex::new(sign_in.token.clone()),
                        sign_in,
                        calls: CallMemory::default(),
                        stage: watch::Sender::new(Stage::Here),
                    };
                    (generation, Some(Arc::new(opening)))
                }
                None => (looked, None),
            };
            state.held = Some(Held {
                generation,
                opening,
            });
        }
        self.known.send_modify(|times| *times += 1);
        Ok(())
    }

    fn pass_to(&self, opening: &Arc<Opening>) -> Pass {
        Pass {
            entrance: self.entrance.clone(),
            opening: opening.clone(),
        }
    }

    #[must_use]
    pub fn is_ending(&self) -> bool {
        hold(&self.entrance.state).door.is_shut()
    }

    #[must_use]
    pub fn whose_is_ending(&self) -> Option<Session> {
        let state = hold(&self.entrance.state);
        let held = state.held.as_ref().filter(|_| state.door.is_shut())?;
        let opening = held.opening.as_ref()?;
        Some(opening.sign_in.session.clone())
    }

    #[must_use]
    pub fn present(&self) -> Option<Pass> {
        let generation = self.generation()?;
        let state = hold(&self.entrance.state);
        let held = state.held.as_ref()?;
        let is_here = held.generation == generation && !state.door.is_shut();
        let opening = held.opening.as_ref().filter(|_| is_here)?;
        Some(self.pass_to(opening))
    }
}

impl Sessions for SignedIn {
    fn current(&self) -> Option<Session> {
        self.present().map(|pass| pass.session().clone())
    }
}
