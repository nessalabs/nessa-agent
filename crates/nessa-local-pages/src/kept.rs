use std::collections::{BTreeSet, HashMap};
use std::future::Future;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use nessa_timer::clock;
use tokio::sync::{watch, OwnedSemaphorePermit, Semaphore};
use uuid::Uuid;

use super::answer::Parts;

const AT_ONCE: usize = 32;
const OF_ONE_CONNECTION: usize = 8;
const WAITING_OF_ONE_CONNECTION: usize = 4;
const A_PLACE_WITHIN: Duration = Duration::from_secs(5);
const KEPT_UNREAD: Duration = Duration::from_secs(30);

#[derive(Clone)]
pub struct RoomForAnswers(Arc<Semaphore>);

impl Default for RoomForAnswers {
    fn default() -> Self {
        Self(Arc::new(Semaphore::new(AT_ONCE)))
    }
}

pub struct Place {
    _of_the_connection: OwnedSemaphorePermit,
    _of_the_gateway: OwnedSemaphorePermit,
}

struct Rest {
    parts: Parts,
    unread: BTreeSet<usize>,
    goes_at: clock::Instant,
    _place: Place,
}

type Kept = Mutex<HashMap<Uuid, Rest>>;

pub struct Answers {
    gateway: RoomForAnswers,
    places: Arc<Semaphore>,
    waiting: Semaphore,
    kept: Arc<Kept>,
    open: watch::Receiver<()>,
}

pub struct Open {
    _tells: watch::Sender<()>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoPart {
    Gone,
    NotAPart,
}

impl Answers {
    pub fn of_a_connection(gateway: RoomForAnswers) -> (Self, Open) {
        let (tells, open) = watch::channel(());
        let answers = Self {
            gateway,
            places: Arc::new(Semaphore::new(OF_ONE_CONNECTION)),
            waiting: Semaphore::new(WAITING_OF_ONE_CONNECTION),
            kept: Arc::default(),
            open,
        };
        (answers, Open { _tells: tells })
    }

    pub async fn while_open<T>(&self, work: impl Future<Output = T>) -> Option<T> {
        let mut open = self.open.clone();
        tokio::select! {
            biased;
            _ = open.changed() => None,
            done = work => Some(done),
        }
    }

    fn place_now(&self) -> Option<Place> {
        Some(Place {
            _of_the_connection: self.places.clone().try_acquire_owned().ok()?,
            _of_the_gateway: self.gateway.0.clone().try_acquire_owned().ok()?,
        })
    }

    pub async fn place(&self) -> Option<Place> {
        if let Some(place) = self.place_now() {
            return Some(place);
        }
        let _waiting = self.waiting.try_acquire().ok()?;
        let both = async {
            Some(Place {
                _of_the_connection: self.places.clone().acquire_owned().await.ok()?,
                _of_the_gateway: self.gateway.0.clone().acquire_owned().await.ok()?,
            })
        };
        clock::timeout(A_PLACE_WITHIN, both).await.ok().flatten()
    }

    pub fn keep(&self, parts: &Parts, place: Place) -> Option<Uuid> {
        let unread: BTreeSet<usize> = parts.later().collect();
        if unread.is_empty() {
            return None;
        }
        let id = Uuid::new_v4();
        let rest = Rest {
            parts: parts.clone(),
            unread,
            goes_at: clock::now() + KEPT_UNREAD,
            _place: place,
        };
        held(&self.kept).insert(id, rest);
        tokio::spawn(ends_unread(Arc::downgrade(&self.kept), id));
        Some(id)
    }

    pub fn part(&self, id: Uuid, start: usize) -> Result<Vec<u8>, NoPart> {
        let mut kept = held(&self.kept);
        let rest = kept.get_mut(&id).ok_or(NoPart::Gone)?;
        let part = rest.parts.from(start).ok_or(NoPart::NotAPart)?.to_vec();
        rest.goes_at = clock::now() + KEPT_UNREAD;
        rest.unread.remove(&start);
        if rest.unread.is_empty() {
            kept.remove(&id);
        }
        Ok(part)
    }
}

fn held(kept: &Kept) -> MutexGuard<'_, HashMap<Uuid, Rest>> {
    kept.lock().unwrap_or_else(PoisonError::into_inner)
}

async fn ends_unread(kept: Weak<Kept>, id: Uuid) {
    loop {
        let goes_at = {
            let Some(kept) = kept.upgrade() else { return };
            let mut kept = held(&kept);
            let Some(rest) = kept.get(&id) else { return };
            if rest.goes_at <= clock::now() {
                kept.remove(&id);
                return;
            }
            rest.goes_at
        };
        clock::sleep_until(goes_at).await;
    }
}

#[cfg(test)]
mod tests;
