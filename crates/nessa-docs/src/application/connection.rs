use crate::domain::{Author, ConnectionEnd, DocRefusal, PersonId, WriterId};
use nessa_docs_core::admission::{change_fits, MAX_WAITING_EVENTS};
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
        here: bool,
        data: Option<Vec<u8>>,
    },
    Ended(ConnectionEnd),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Piece<'a> {
    pub at: u32,
    pub data: &'a [u8],
    pub more: bool,
}

#[derive(Default)]
pub(super) struct Pieces {
    next: u32,
    bytes: Vec<u8>,
}

impl Pieces {
    pub(super) fn add(
        &mut self,
        piece: Piece<'_>,
        document_bytes: usize,
    ) -> Result<Option<Vec<u8>>, DocRefusal> {
        if piece.at == 0 {
            *self = Self::default();
        } else if piece.more && piece.at.checked_add(1) == Some(self.next) {
            return Ok(None);
        }
        if piece.at != self.next {
            *self = Self::default();
            return Err(DocRefusal::InvalidChange);
        }
        if !change_fits(self.bytes.len(), piece.data.len(), document_bytes) {
            *self = Self::default();
            return Err(DocRefusal::TooLarge);
        }
        self.bytes.extend_from_slice(piece.data);
        self.next = piece.at.saturating_add(1);
        Ok((!piece.more).then(|| std::mem::take(self).bytes))
    }
}

pub(super) struct Connection {
    pub(super) author: Author,
    pub(super) writer: WriterId,
    pub(super) can_write: bool,
    pub(super) presence: Option<Vec<u8>>,
    pub(super) pieces: Pieces,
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
                presence: None,
                pieces: Pieces::default(),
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

    pub(super) fn here(&self) -> LiveEvent {
        LiveEvent::Presence {
            writer: self.writer,
            by: self.author.clone(),
            here: true,
            data: self.presence.clone(),
        }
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

#[derive(Clone)]
pub struct LiveEnd(Arc<OnceLock<ConnectionEnd>>);

impl LiveEnd {
    pub fn is_over(&self) -> bool {
        self.0.get().is_some()
    }
}

impl LiveEvents {
    pub fn end(&self) -> LiveEnd {
        LiveEnd(self.ended.clone())
    }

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
