use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use async_trait::async_trait;
use nessa_auth::domain::{OrganizationId, PrincipalId};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ConnectionId(u64);

impl ConnectionId {
    pub fn number(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Default)]
pub struct ConnectionIds {
    given: AtomicU64,
}

impl ConnectionIds {
    pub fn next(&self) -> ConnectionId {
        ConnectionId(self.given.fetch_add(1, Ordering::Relaxed))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub name: &'static str,
    pub payload: Value,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConnectionGone;

#[async_trait]
pub trait Tell: Send + Sync {
    async fn tell(&self, event: Event) -> Result<(), ConnectionGone>;
}

#[derive(Clone)]
pub struct Opened {
    pub id: ConnectionId,
    pub organization: OrganizationId,
    pub principal: PrincipalId,
    pub tell: Arc<dyn Tell>,
}

pub type UntilItEnds = Box<dyn Send + Sync>;

pub trait OnConnection: Send + Sync {
    fn opened(&self, connection: Opened) -> UntilItEnds;
}

#[derive(Clone, Default)]
pub struct OnConnections {
    areas: Vec<Arc<dyn OnConnection>>,
}

impl OnConnections {
    pub fn new(areas: Vec<Arc<dyn OnConnection>>) -> Self {
        Self { areas }
    }
}

impl OnConnection for OnConnections {
    fn opened(&self, connection: Opened) -> UntilItEnds {
        let kept: Vec<UntilItEnds> = self
            .areas
            .iter()
            .filter_map(|area| {
                let connection = connection.clone();
                catch_unwind(AssertUnwindSafe(|| area.opened(connection))).ok()
            })
            .collect();
        Box::new(EndsEach(kept))
    }
}

struct EndsEach(Vec<UntilItEnds>);

impl Drop for EndsEach {
    fn drop(&mut self) {
        for kept in self.0.drain(..) {
            let _ = catch_unwind(AssertUnwindSafe(|| drop(kept)));
        }
    }
}

type Kept<T> = Arc<Mutex<HashMap<ConnectionId, Arc<T>>>>;

pub struct PerConnection<T> {
    kept: Kept<T>,
}

impl<T> Default for PerConnection<T> {
    fn default() -> Self {
        Self {
            kept: Arc::default(),
        }
    }
}

impl<T: Send + Sync + 'static> PerConnection<T> {
    #[must_use = "what is kept goes when this is dropped"]
    pub fn keep(&self, id: ConnectionId, what: T) -> UntilItEnds {
        let what = Arc::new(what);
        let replaced = held(&self.kept).insert(id, what.clone());
        drop(replaced);
        Box::new(Forgets {
            kept: self.kept.clone(),
            id,
            what: Arc::downgrade(&what),
        })
    }

    pub fn find(&self, id: ConnectionId) -> Option<Arc<T>> {
        held(&self.kept).get(&id).cloned()
    }
}

struct Forgets<T> {
    kept: Kept<T>,
    id: ConnectionId,
    what: Weak<T>,
}

impl<T> Drop for Forgets<T> {
    fn drop(&mut self) {
        let mut kept = held(&self.kept);
        let is_ours = kept
            .get(&self.id)
            .is_some_and(|there| Weak::ptr_eq(&Arc::downgrade(there), &self.what));
        let forgotten = is_ours.then(|| kept.remove(&self.id)).flatten();
        drop(kept);
        drop(forgotten);
    }
}

fn held<T>(
    kept: &Mutex<HashMap<ConnectionId, Arc<T>>>,
) -> MutexGuard<'_, HashMap<ConnectionId, Arc<T>>> {
    kept.lock().unwrap_or_else(PoisonError::into_inner)
}
