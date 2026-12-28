use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use async_trait::async_trait;
use nessa_auth_ports::domain::{CredentialId, OrganizationId, PrincipalId};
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
    pub credential: CredentialId,
    pub tell: Arc<dyn Tell>,
}

pub type UntilItEnds = Box<dyn Send + Sync>;

pub trait OnConnection: Send + Sync {
    fn opened(&self, connection: Opened) -> UntilItEnds;
}

#[derive(Clone, Default)]
pub struct OnConnections {
    areas: Vec<(&'static str, Arc<dyn OnConnection>)>,
}

impl OnConnections {
    #[must_use]
    pub fn and(mut self, name: &'static str, area: Arc<dyn OnConnection>) -> Self {
        self.areas.push((name, area));
        self
    }
}

impl OnConnection for OnConnections {
    fn opened(&self, connection: Opened) -> UntilItEnds {
        let id = connection.id;
        let kept = self.areas.iter().filter_map(|(area, on_connection)| {
            let connection = connection.clone();
            let kept = catch_unwind(AssertUnwindSafe(|| on_connection.opened(connection)))
                .map_err(|_| broke(area, id, "opened"))
                .ok()?;
            Some((*area, kept))
        });
        Box::new(EndsEach {
            id,
            kept: kept.collect(),
        })
    }
}

struct EndsEach {
    id: ConnectionId,
    kept: Vec<(&'static str, UntilItEnds)>,
}

fn broke(area: &str, connection: ConnectionId, at: &str) {
    tracing::error!(
        area,
        connection = connection.number(),
        at,
        "an area broke while a connection came or went"
    );
}

impl Drop for EndsEach {
    fn drop(&mut self) {
        for (area, kept) in self.kept.drain(..) {
            if catch_unwind(AssertUnwindSafe(|| drop(kept))).is_err() {
                broke(area, self.id, "ended");
            }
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

pub struct ChangeWatchers {
    event: &'static str,
    watchers: PerConnection<ChangeWatcher>,
    changed: tokio::sync::watch::Sender<u64>,
}

impl ChangeWatchers {
    pub fn new(event: &'static str) -> Self {
        let (changed, _) = tokio::sync::watch::channel(0);
        Self {
            event,
            watchers: PerConnection::default(),
            changed,
        }
    }

    pub fn opened(&self, connection: Opened) -> UntilItEnds {
        self.watchers
            .keep(connection.id, ChangeWatcher::new(connection.tell))
    }

    pub fn watch(&self, connection: ConnectionId) {
        let changes = self.changed.subscribe();
        if let Some(watcher) = self.watchers.find(connection) {
            watcher.watch(self.event, changes);
        }
    }

    pub fn notify(&self) {
        self.changed.send_modify(|revision| {
            *revision = revision.wrapping_add(1);
        });
    }
}

struct ChangeWatcher {
    tell: Arc<dyn Tell>,
    task: Mutex<Option<tokio::task::AbortHandle>>,
}

impl ChangeWatcher {
    fn new(tell: Arc<dyn Tell>) -> Self {
        Self {
            tell,
            task: Mutex::new(None),
        }
    }

    fn watch(&self, event: &'static str, mut changes: tokio::sync::watch::Receiver<u64>) {
        let mut task = self.task.lock().unwrap_or_else(PoisonError::into_inner);
        if task.is_some() {
            return;
        }
        let tell = self.tell.clone();
        *task = Some(
            tokio::spawn(async move {
                while changes.changed().await.is_ok() {
                    let event = Event {
                        name: event,
                        payload: serde_json::json!({}),
                    };
                    if let Err(ConnectionGone) = tell.tell(event).await {
                        break;
                    }
                }
            })
            .abort_handle(),
        );
    }
}

impl Drop for ChangeWatcher {
    fn drop(&mut self) {
        if let Some(task) = self
            .task
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
        {
            task.abort();
        }
    }
}
