use crate::domain::{Author, ConnectionEnd, PersonId, WriterId};
use nessa_docs_core::admission::MAX_WAITING_EVENTS;
use std::sync::{Arc, OnceLock};
use tokio::sync::mpsc;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LiveEvent {
    Changed {
        seq: u64,
        change: Arc<[u8]>,
        by: Author,
    },
    Presence {
        writer: WriterId,
        by: Author,
        data: Option<Vec<u8>>,
    },
    Ended(ConnectionEnd),
}

pub(super) struct Connection {
    pub(super) author: Author,
    pub(super) writer: WriterId,
    pub(super) can_write: bool,
    pub(super) shows_presence: bool,
    pub(super) pieces: Vec<u8>,
    events: mpsc::Sender<LiveEvent>,
    ended: Arc<OnceLock<ConnectionEnd>>,
}

impl Connection {
    pub(super) fn open(author: Author, writer: WriterId, can_write: bool) -> (Self, LiveEvents) {
        let (sender, receiver) = mpsc::channel(MAX_WAITING_EVENTS);
        let ended = Arc::new(OnceLock::new());
        (
            Self {
                author,
                writer,
                can_write,
                shows_presence: false,
                pieces: Vec::new(),
                events: sender,
                ended: ended.clone(),
            },
            LiveEvents {
                events: receiver,
                ended,
                told: false,
            },
        )
    }

    pub(super) fn person(&self) -> &PersonId {
        &self.author.person
    }

    pub(super) fn send(&self, event: LiveEvent) -> bool {
        self.events.try_send(event).is_ok()
    }

    pub(super) fn show(&self, event: LiveEvent) {
        if self.events.capacity() > MAX_WAITING_EVENTS / 2 {
            let _full_or_gone = self.events.try_send(event);
        }
    }

    pub(super) fn is_gone(&self) -> bool {
        self.events.is_closed()
    }

    pub(super) fn end(self, reason: ConnectionEnd) {
        self.ended.get_or_init(|| reason);
    }
}

pub struct LiveEvents {
    events: mpsc::Receiver<LiveEvent>,
    ended: Arc<OnceLock<ConnectionEnd>>,
    told: bool,
}

impl LiveEvents {
    pub async fn next(&mut self) -> Option<LiveEvent> {
        if self.told {
            return None;
        }
        if self.ended.get().is_none() {
            if let Some(event) = self.events.recv().await {
                if self.ended.get().is_none() {
                    return Some(event);
                }
            }
        }
        self.told = true;
        let reason = self.ended.get().copied().unwrap_or(ConnectionEnd::Reload);
        Some(LiveEvent::Ended(reason))
    }
}
