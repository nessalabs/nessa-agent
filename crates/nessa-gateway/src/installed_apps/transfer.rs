//! App package bytes held for one socket connection in parts, past one frame.
//!
//! ```text
//! apps.transferBegin {size, digest} ──▶ Receiving (room taken)
//! apps.transferWrite at the offset it stands at ──▶ Receiving
//!     last part, size and SHA-256 match ──▶ Complete
//!     out of order, too long, or a mismatch ──▶ ended
//! an answer too large for one frame ──▶ Complete (the gateway's own bytes)
//! Complete ──▶ read in ranges; the read of its last range ends it
//! Complete ──▶ used by apps.starter / review / install, which ends it
//! untouched for TRANSFER_IDLE, its connection closes, or the gateway
//!     restarts ──▶ ended
//! ```
//!
//! The model is docs/state/services/gateway/app-package-transfer.md. A
//! transfer is framing, not a resource: it lives in the [`Transfers`] of the
//! connection that made it and no other connection can name it, so there is
//! no question of who may reach it. Any id this connection does not hold is
//! `NotFound`. Only a complete transfer is read or used, so every byte
//! handed on is the size and digest begun. Each transfer has one consumer and
//! ends at that use, so the room it took is free again at once. The room is
//! the gateway's, shared by every connection, and a transfer gives its share
//! back when it ends however it ends, a closed connection included. The
//! digest proves only that the parts arrived whole; what they decode to is
//! verified again by whatever uses them.
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::time::Instant;

use nessa_app_package::MAX_ENCODED_BYTES;
use sha2::{Digest, Sha256};
use uuid::Uuid;

/// The most bytes one transfer holds: the JSON of a package of the whole
/// profile, every field base64. The product schema publishes it.
pub use nessa_protocol::product::generated::MAX_APP_TRANSFER_BYTES as MAX_TRANSFER_BYTES;
/// The most bytes one part carries; its base64 fits a socket frame. The
/// product schema publishes it.
pub use nessa_protocol::product::generated::MAX_APP_TRANSFER_PART_BYTES as MAX_TRANSFER_PART_BYTES;
/// Transfers held at once, across the gateway.
pub const MAX_TRANSFERS: usize = 8;
/// Transfers one connection holds at once: a review and an install in
/// flight together, each with its answer.
pub const MAX_CONNECTION_TRANSFERS: usize = 4;
/// How long a transfer is kept after it was last touched.
pub const TRANSFER_IDLE: Duration = Duration::from_secs(600);

const _: () = assert!(MAX_ENCODED_BYTES + 256 * 1024 <= MAX_TRANSFER_BYTES as usize);

/// The gateway's room for held transfers, shared by every connection. It is
/// the one authority on when each transfer was last touched, so a transfer
/// left idle on a connection that stays open still gives its share back to
/// the next connection that asks for room.
#[derive(Default)]
pub struct TransferRoom {
    slots: Mutex<HashMap<u64, Instant>>,
    next: AtomicU64,
}

impl TransferRoom {
    fn slots(&self) -> MutexGuard<'_, HashMap<u64, Instant>> {
        self.slots.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A share of the room for a transfer begun `now`, once every share
    /// untouched for [`TRANSFER_IDLE`] is reclaimed, whichever connection
    /// holds it.
    fn take(self: &Arc<Self>, now: Instant) -> Option<Slot> {
        let mut slots = self.slots();
        slots.retain(|_, touched| live(*touched, now));
        if slots.len() >= MAX_TRANSFERS {
            return None;
        }
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        slots.insert(id, now);
        Some(Slot {
            room: Arc::clone(self),
            id,
        })
    }

    /// Mark `slot` touched `now`; false, and its share is reclaimed, when it
    /// was already idle past [`TRANSFER_IDLE`] or reclaimed.
    fn touch(&self, slot: &Slot, now: Instant) -> bool {
        let mut slots = self.slots();
        match slots.get_mut(&slot.id) {
            Some(touched) if live(*touched, now) => {
                *touched = now;
                true
            }
            _ => {
                slots.remove(&slot.id);
                false
            }
        }
    }

    /// Whether `slot` still holds its share `now`.
    fn holds(&self, slot: &Slot, now: Instant) -> bool {
        self.slots()
            .get(&slot.id)
            .is_some_and(|touched| live(*touched, now))
    }

    /// How many transfers the gateway holds now.
    pub fn held(&self) -> usize {
        self.slots().len()
    }
}

fn live(touched: Instant, now: Instant) -> bool {
    now.saturating_duration_since(touched) < TRANSFER_IDLE
}

/// One transfer's share of the room, given back when the transfer ends.
struct Slot {
    room: Arc<TransferRoom>,
    id: u64,
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.room.slots().remove(&self.id);
    }
}

/// A complete transfer, as an answer names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldTransfer {
    pub transfer_id: String,
    pub size: u64,
    pub digest: String,
}

/// Why a transfer step was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransferError {
    /// No transfer with that id is held for this caller.
    NotFound,
    /// A part out of order, more bytes than begun, or a whole that is not
    /// the size and digest begun. The transfer ended.
    Mismatch,
    /// Larger than any package the profile allows.
    TooLarge,
    /// As many transfers are held as the gateway, or this connection, keeps.
    Capacity,
    /// The request itself is malformed: a size of zero, a digest that is not
    /// hex SHA-256, an empty part that is not the last, a range of nothing.
    Invalid,
}

/// What a part was answered with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Written {
    pub received: u64,
    pub complete: bool,
}

enum Stage {
    Receiving(Box<Sha256>),
    Complete,
}

struct Held {
    size: u64,
    digest: [u8; 32],
    bytes: Vec<u8>,
    stage: Stage,
    slot: Slot,
}

/// Every transfer one connection holds. One instance per connection, behind
/// one lock, so each step sees what the last one left; dropped with the
/// connection, which ends them all.
pub struct Transfers {
    held: HashMap<String, Held>,
    room: Arc<TransferRoom>,
}

impl Transfers {
    pub fn new(room: Arc<TransferRoom>) -> Self {
        Self {
            held: HashMap::new(),
            room,
        }
    }

    fn slot(&mut self, now: Instant) -> Result<Slot, TransferError> {
        self.sweep(now);
        if self.held.len() >= MAX_CONNECTION_TRANSFERS {
            return Err(TransferError::Capacity);
        }
        self.room.take(now).ok_or(TransferError::Capacity)
    }

    /// Open a transfer of `size` bytes whose SHA-256 is `digest`.
    pub fn begin(
        &mut self,
        size: u64,
        digest: &str,
        now: Instant,
    ) -> Result<String, TransferError> {
        let digest = parse_digest(digest).ok_or(TransferError::Invalid)?;
        if size == 0 {
            return Err(TransferError::Invalid);
        }
        if size > MAX_TRANSFER_BYTES {
            return Err(TransferError::TooLarge);
        }
        let slot = self.slot(now)?;
        let id = Uuid::new_v4().to_string();
        self.held.insert(
            id.clone(),
            Held {
                size,
                digest,
                bytes: Vec::new(),
                stage: Stage::Receiving(Box::default()),
                slot,
            },
        );
        Ok(id)
    }

    /// Hold `bytes` the gateway made, complete, for this connection to read
    /// back.
    pub fn hold(&mut self, bytes: Vec<u8>, now: Instant) -> Result<HeldTransfer, TransferError> {
        let size = bytes.len() as u64;
        if size == 0 {
            return Err(TransferError::Invalid);
        }
        if size > MAX_TRANSFER_BYTES {
            return Err(TransferError::TooLarge);
        }
        let slot = self.slot(now)?;
        let digest: [u8; 32] = Sha256::digest(&bytes).into();
        let id = Uuid::new_v4().to_string();
        self.held.insert(
            id.clone(),
            Held {
                size,
                digest,
                bytes,
                stage: Stage::Complete,
                slot,
            },
        );
        Ok(HeldTransfer {
            transfer_id: id,
            size,
            digest: hex::encode(digest),
        })
    }

    /// Take one part at `offset`. Every refusal of a part of a transfer still
    /// receiving ends it; a part for a complete transfer changes nothing.
    pub fn write(
        &mut self,
        id: &str,
        offset: u64,
        data: &[u8],
        last: bool,
        now: Instant,
    ) -> Result<Written, TransferError> {
        if data.len() > MAX_TRANSFER_PART_BYTES || (data.is_empty() && !last) {
            return Err(TransferError::Invalid);
        }
        let held = self.touched(id, now)?;
        let received = held.bytes.len() as u64;
        // A part after the last changes nothing: the bytes stay as checked.
        let Stage::Receiving(hasher) = &mut held.stage else {
            return Err(TransferError::Mismatch);
        };
        let fits = offset == received
            && received
                .checked_add(data.len() as u64)
                .is_some_and(|end| end <= held.size);
        if !fits {
            self.held.remove(id);
            return Err(TransferError::Mismatch);
        }
        hasher.update(data);
        held.bytes.extend_from_slice(data);
        let received = held.bytes.len() as u64;
        if !last {
            return Ok(Written {
                received,
                complete: false,
            });
        }
        let whole = received == held.size && {
            let hasher = std::mem::take(hasher);
            <[u8; 32]>::from((*hasher).finalize()) == held.digest
        };
        if !whole {
            self.held.remove(id);
            return Err(TransferError::Mismatch);
        }
        held.stage = Stage::Complete;
        Ok(Written {
            received,
            complete: true,
        })
    }

    /// Up to `max_bytes` of a complete transfer from `offset`; empty past its
    /// end. The range that reaches its end is its one use, and ends it.
    pub fn read(
        &mut self,
        id: &str,
        offset: u64,
        max_bytes: usize,
        now: Instant,
    ) -> Result<Vec<u8>, TransferError> {
        if max_bytes == 0 || max_bytes > MAX_TRANSFER_PART_BYTES {
            return Err(TransferError::Invalid);
        }
        let bytes = self.complete(id, now)?;
        let start = usize::try_from(offset).map_or(bytes.len(), |start| start.min(bytes.len()));
        let end = start.saturating_add(max_bytes).min(bytes.len());
        let range = bytes[start..end].to_vec();
        if end == bytes.len() {
            self.held.remove(id);
        }
        Ok(range)
    }

    /// The whole of a complete transfer, for the one method that uses it.
    /// It ends here, whatever that method then answers: a retry sends the
    /// bytes again.
    pub fn take(&mut self, id: &str, now: Instant) -> Result<Vec<u8>, TransferError> {
        self.complete(id, now)?;
        Ok(self
            .held
            .remove(id)
            .map(|held| held.bytes)
            .unwrap_or_default())
    }

    fn complete(&mut self, id: &str, now: Instant) -> Result<&[u8], TransferError> {
        if !matches!(
            self.held.get(id).map(|held| &held.stage),
            Some(Stage::Complete)
        ) {
            return Err(TransferError::NotFound);
        }
        Ok(&self.touched(id, now)?.bytes)
    }

    /// The transfer `id`, touched `now`; one the room reclaimed as idle ends.
    fn touched(&mut self, id: &str, now: Instant) -> Result<&mut Held, TransferError> {
        let held = self.held.get(id).ok_or(TransferError::NotFound)?;
        if !self.room.touch(&held.slot, now) {
            self.held.remove(id);
            return Err(TransferError::NotFound);
        }
        self.held.get_mut(id).ok_or(TransferError::NotFound)
    }

    /// End every transfer of this connection whose share the room no longer
    /// holds: untouched for [`TRANSFER_IDLE`].
    fn sweep(&mut self, now: Instant) {
        let room = &self.room;
        self.held.retain(|_, held| room.holds(&held.slot, now));
    }
}

fn parse_digest(text: &str) -> Option<[u8; 32]> {
    if text.len() != 64 || !text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return None;
    }
    let mut digest = [0; 32];
    hex::decode_to_slice(text, &mut digest).ok()?;
    Some(digest)
}

#[cfg(test)]
#[path = "../../tests/installed_apps/transfer.rs"]
mod tests;
