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
    events: VecDeque<ExecutionEvent>,
    bytes: usize,
    gap: bool,
}

fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

impl TurnFeed {
    pub(crate) const MOST_EVENTS: usize = 256;
    /// Eight of the largest text events. The newest event is kept whatever its size.
    pub(crate) const MOST_BYTES: usize = 8 * ExecutionEvent::MAX_MESSAGE_CHUNK_BYTES;

    fn put(&self, event: ExecutionEvent) {
        {
            let mut unread = lock(&self.unread);
            unread.bytes += event.retained_bytes();
            unread.events.push_back(event);
            while unread.events.len() > 1
                && (unread.events.len() > Self::MOST_EVENTS || unread.bytes > Self::MOST_BYTES)
            {
                let lost = unread.events.pop_front();
                unread.bytes -= lost.map_or(0, |event| event.retained_bytes());
                unread.gap = true;
            }
        }
        self.arrived.notify_one();
    }

    /// Say that events came before this feed was opened.
    pub(crate) fn began_late(&self) {
        lock(&self.unread).gap = true;
    }

    /// The next unread entry, if there is one.
    pub(crate) fn take(&self) -> Option<Fed> {
        let mut unread = lock(&self.unread);
        if std::mem::take(&mut unread.gap) {
            return Some(Fed::Gap);
        }
        let event = unread.events.pop_front()?;
        unread.bytes -= event.retained_bytes();
        Some(Fed::Event(Box::new(event)))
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
            all: broadcast::channel(256).0,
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

    pub(super) fn send(&self, event: ExecutionEvent) {
        let readers: Vec<_> = lock(&self.feeds)
            .get(event.execution_id())
            .into_iter()
            .flatten()
            .filter_map(Weak::upgrade)
            .collect();
        for reader in readers {
            reader.put(event.clone());
        }
        let _no_reader_is_fine = self.all.send(event);
    }
}

#[cfg(test)]
#[path = "../../../tests/application/agent_execution/agents/live_events.rs"]
mod tests;
