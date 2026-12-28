//! Live events, to one shared stream and to the readers of a single turn.
//!
//! ```text
//! invocation ──send──▶ LiveEvents ──▶ broadcast ──▶ AgentEvents (every turn)
//!                          └────────▶ TurnFeed (one turn, one reader)
//! ```
//! A feed holds what its reader has not taken yet, at most
//! [`TurnFeed::MOST_EVENTS`] events and [`TurnFeed::MOST_BYTES`] bytes. A slow
//! reader loses the oldest ones and is told so; it never slows the turn down.

use crate::agent_execution::executions::ExecutionEvent;
use nessa_agent_domain::agent_execution::executions::ExecutionId;
use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex, MutexGuard, PoisonError, Weak},
};
use tokio::sync::{broadcast, Notify};

/// One entry of a [`TurnFeed`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Fed {
    /// The next event.
    Event(Box<ExecutionEvent>),
    /// Events were lost here.
    Gap,
}

/// The unread events of one turn, for one reader.
#[derive(Default)]
pub(crate) struct TurnFeed {
    unread: Mutex<Unread>,
    arrived: Notify,
}

#[derive(Default)]
struct Unread {
    entries: VecDeque<Fed>,
    bytes: usize,
    /// Events were lost before the first entry.
    gap: bool,
}

impl Fed {
    fn bytes(&self) -> usize {
        match self {
            Self::Event(event) => event.retained_bytes(),
            Self::Gap => 0,
        }
    }
}

fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

impl TurnFeed {
    pub(crate) const MOST_EVENTS: usize = 256;
    /// Eight of the largest text events. The newest event is kept whatever its size.
    pub(crate) const MOST_BYTES: usize = 8 * ExecutionEvent::MAX_MESSAGE_CHUNK_BYTES;

    fn put(&self, entry: Fed) {
        {
            let mut unread = lock(&self.unread);
            unread.bytes += entry.bytes();
            unread.entries.push_back(entry);
            while unread.entries.len() > 1
                && (unread.entries.len() > Self::MOST_EVENTS || unread.bytes > Self::MOST_BYTES)
            {
                let lost = unread.entries.pop_front();
                unread.bytes -= lost.map_or(0, |entry| entry.bytes());
                unread.gap = true;
            }
        }
        self.arrived.notify_one();
    }

    /// Say that events came before this feed was opened.
    pub(crate) fn began_late(&self) {
        lock(&self.unread).gap = true;
        self.arrived.notify_one();
    }

    /// The next unread entry, if there is one.
    pub(crate) fn take(&self) -> Option<Fed> {
        let mut unread = lock(&self.unread);
        if std::mem::take(&mut unread.gap) {
            return Some(Fed::Gap);
        }
        let entry = unread.entries.pop_front()?;
        unread.bytes -= entry.bytes();
        Some(entry)
    }

    /// Wait until an event was put in after the last wait ended.
    pub(crate) async fn arrived(&self) {
        self.arrived.notified().await;
    }
}

pub(super) struct LiveEvents {
    all: broadcast::Sender<ExecutionEvent>,
    feeds: Mutex<HashMap<ExecutionId, Vec<Weak<TurnFeed>>>>,
}

impl LiveEvents {
    pub(super) fn new() -> Self {
        Self {
            all: broadcast::channel(TurnFeed::MOST_EVENTS).0,
            feeds: Mutex::default(),
        }
    }

    pub(super) fn subscribe(&self) -> broadcast::Receiver<ExecutionEvent> {
        self.all.subscribe()
    }

    /// Open a feed of `turn`'s events from here on. Dropping it closes it.
    pub(super) fn follow(&self, turn: ExecutionId) -> Arc<TurnFeed> {
        let feed = Arc::new(TurnFeed::default());
        let mut feeds = lock(&self.feeds);
        feeds.retain(|_, readers| {
            readers.retain(|reader| reader.strong_count() > 0);
            !readers.is_empty()
        });
        feeds.entry(turn).or_default().push(Arc::downgrade(&feed));
        feed
    }

    fn readers(&self, turn: &ExecutionId) -> Vec<Arc<TurnFeed>> {
        lock(&self.feeds)
            .get(turn)
            .into_iter()
            .flatten()
            .filter_map(Weak::upgrade)
            .collect()
    }

    /// Tell `turn`'s readers that an event will not come: it could not be saved.
    pub(super) fn lost(&self, turn: &ExecutionId) {
        for reader in self.readers(turn) {
            reader.put(Fed::Gap);
        }
    }

    pub(super) fn send(&self, event: ExecutionEvent) {
        for reader in self.readers(event.execution_id()) {
            reader.put(Fed::Event(Box::new(event.clone())));
        }
        let _no_reader_is_fine = self.all.send(event);
    }
}

#[cfg(test)]
#[path = "../../../tests/application/agent_execution/agents/live_events.rs"]
mod tests;
