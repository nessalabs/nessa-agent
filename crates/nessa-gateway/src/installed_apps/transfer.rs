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
//! transfer is framing, not a resource: it is named by the connection that
//! made it, through that connection's [`Transfers`], and no other connection
//! can name it, so there is no question of who may reach it. Any id this connection does not hold is
//! `NotFound`. Only a complete transfer is read or used, so every byte
//! handed on is the size and digest begun. Each transfer has one consumer and
//! ends at that use, so the room it took is free again at once. The room is
//! the gateway's, shared by every connection: it keeps every transfer's bytes
//! and touch time, so however a transfer ends, idle on a connection still
//! open or with its connection closed, its bytes and room go together. The
//! digest proves only that the parts arrived whole; what they decode to is
//! verified again by whatever uses them.
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use nessa_timer::clock::Instant;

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

/// The gateway's room for held transfers, shared by every connection. It
/// holds every transfer's bytes and when each was last touched, so a
/// transfer left idle on a connection that stays open ends, bytes and all,
/// as soon as any connection next steps, and its room is free again.
#[derive(Default)]
pub struct TransferRoom {
    held: Mutex<HashMap<Key, Held>>,
    connections: AtomicU64,
}

impl TransferRoom {
    /// The held transfers, every one untouched for [`TRANSFER_IDLE`] ended
    /// first, whichever connection holds it.
    fn held(&self, now: Instant) -> MutexGuard<'_, HashMap<Key, Held>> {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        held.retain(|_, held| now.saturating_duration_since(held.touched) < TRANSFER_IDLE);
        held
    }

    /// How many transfers the gateway holds, and how many bytes they keep.
    pub fn holding(&self) -> (usize, usize) {
        let held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        (
            held.len(),
            held.values().map(|held| held.bytes.capacity()).sum(),
        )
    }
}

/// A transfer is named by the connection that holds it and its id: a
/// connection looks up only its own, so it can never reach another's.
type Key = (u64, String);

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
    touched: Instant,
}

/// One connection's handle on the transfers it holds in the gateway's room.
/// Dropped with the connection, which ends them all.
pub struct Transfers {
    room: Arc<TransferRoom>,
    connection: u64,
}

impl Drop for Transfers {
    fn drop(&mut self) {
        let connection = self.connection;
        self.room
            .held
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|(holder, _), _| *holder != connection);
    }
}

impl Transfers {
    pub fn new(room: Arc<TransferRoom>) -> Self {
        let connection = room.connections.fetch_add(1, Ordering::Relaxed);
        Self { room, connection }
    }

    fn key(&self, id: &str) -> Key {
        (self.connection, id.to_owned())
    }

    /// Keep `held` as a new transfer of this connection, room allowing.
    fn add(&self, held: Held, now: Instant) -> Result<String, TransferError> {
        let mut all = self.room.held(now);
        let mine = all
            .keys()
            .filter(|(holder, _)| *holder == self.connection)
            .count();
        if mine >= MAX_CONNECTION_TRANSFERS || all.len() >= MAX_TRANSFERS {
            return Err(TransferError::Capacity);
        }
        let id = Uuid::new_v4().to_string();
        all.insert(self.key(&id), held);
        Ok(id)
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
        self.add(
            Held {
                size,
                digest,
                bytes: Vec::new(),
                stage: Stage::Receiving(Box::default()),
                touched: now,
            },
            now,
        )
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
        let digest: [u8; 32] = Sha256::digest(&bytes).into();
        let transfer_id = self.add(
            Held {
                size,
                digest,
                bytes,
                stage: Stage::Complete,
                touched: now,
            },
            now,
        )?;
        Ok(HeldTransfer {
            transfer_id,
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
        let key = self.key(id);
        let mut all = self.room.held(now);
        let held = all.get_mut(&key).ok_or(TransferError::NotFound)?;
        held.touched = now;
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
            all.remove(&key);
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
            all.remove(&key);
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
        let key = self.key(id);
        let mut all = self.room.held(now);
        let bytes = &complete(&mut all, &key, now)?.bytes;
        let start = usize::try_from(offset).map_or(bytes.len(), |start| start.min(bytes.len()));
        let end = start.saturating_add(max_bytes).min(bytes.len());
        let range = bytes[start..end].to_vec();
        if end == bytes.len() {
            all.remove(&key);
        }
        Ok(range)
    }

    /// The whole of a complete transfer, for the one method that uses it.
    /// It ends here, whatever that method then answers: a retry sends the
    /// bytes again.
    pub fn take(&mut self, id: &str, now: Instant) -> Result<Vec<u8>, TransferError> {
        let key = self.key(id);
        let mut all = self.room.held(now);
        complete(&mut all, &key, now)?;
        Ok(all.remove(&key).map(|held| held.bytes).unwrap_or_default())
    }
}

/// This connection's complete transfer under `key`, touched `now`.
fn complete<'a>(
    all: &'a mut HashMap<Key, Held>,
    key: &Key,
    now: Instant,
) -> Result<&'a mut Held, TransferError> {
    let held = all
        .get_mut(key)
        .filter(|held| matches!(held.stage, Stage::Complete))
        .ok_or(TransferError::NotFound)?;
    held.touched = now;
    Ok(held)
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
