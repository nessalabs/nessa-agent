use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use nessa_timer::clock::Instant;

use nessa_app_package::MAX_ENCODED_BYTES;
use sha2::{Digest, Sha256};
use uuid::Uuid;

pub const MAX_TRANSFER_BYTES: u64 = 3 * 1024 * 1024;
pub const MAX_TRANSFER_PART_BYTES: usize = 32 * 1024;
pub const MAX_TRANSFERS: usize = 8;
pub const MAX_CONNECTION_TRANSFERS: usize = 4;
pub const TRANSFER_IDLE: Duration = Duration::from_secs(600);

const _: () = assert!(MAX_ENCODED_BYTES + 256 * 1024 <= MAX_TRANSFER_BYTES as usize);

#[derive(Default)]
pub struct TransferRoom {
    held: Mutex<HashMap<Key, Held>>,
    connections: AtomicU64,
}

impl TransferRoom {
    fn held(&self, now: Instant) -> MutexGuard<'_, HashMap<Key, Held>> {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        held.retain(|_, held| now.saturating_duration_since(held.touched) < TRANSFER_IDLE);
        held
    }

    pub fn holding(&self) -> (usize, usize) {
        let held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        (
            held.len(),
            held.values().map(|held| held.bytes.capacity()).sum(),
        )
    }
}

type Key = (u64, String);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldTransfer {
    pub transfer_id: String,
    pub size: u64,
    pub digest: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransferError {
    NotFound,
    Mismatch,
    TooLarge,
    Capacity,
    Invalid,
}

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

    pub fn take(&mut self, id: &str, now: Instant) -> Result<Vec<u8>, TransferError> {
        let key = self.key(id);
        let mut all = self.room.held(now);
        complete(&mut all, &key, now)?;
        Ok(all.remove(&key).map(|held| held.bytes).unwrap_or_default())
    }
}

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
#[path = "../tests/transfer.rs"]
mod tests;
