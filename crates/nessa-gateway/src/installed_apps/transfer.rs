//! App package bytes held for their owner in parts, past one socket frame.
//!
//! ```text
//! apps.transferBegin {size, digest} ──▶ Receiving (room taken)
//! apps.transferWrite at the offset it stands at ──▶ Receiving
//!     last part, size and SHA-256 match ──▶ Complete
//!     out of order, too long, or a mismatch ──▶ ended
//! an answer too large for one frame ──▶ Complete (the gateway's own bytes)
//! Complete ──▶ read in ranges; the read of its last range ends it
//! Complete ──▶ used by apps.starter / review / install, which ends it
//! untouched for TRANSFER_IDLE, or the gateway restarts ──▶ ended
//! ```
//!
//! The model is docs/state/services/gateway/app-package-transfer.md. A
//! transfer is its owner's alone, and [`TransferPolicyEvaluator`] (Cedar)
//! decides who that is: any caller it refuses, or every caller when it cannot
//! answer, hears `NotFound`, as for an id that never existed. Only a complete transfer is read or used, so
//! every byte handed on is the size and digest begun. Each transfer has one
//! consumer and ends at that use, so the room it took is free again at once
//! and only abandoned transfers wait out the idle time. The digest proves only
//! that the parts arrived whole; what they decode to is verified again by
//! whatever uses them.
use std::collections::HashMap;
use std::sync::Arc;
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
/// How long a transfer is kept after it was last touched.
pub const TRANSFER_IDLE: Duration = Duration::from_secs(600);

const _: () = assert!(MAX_ENCODED_BYTES + 256 * 1024 <= MAX_TRANSFER_BYTES as usize);

/// Who a transfer belongs to: the principal that began it, or whose answer
/// made it, in its organization.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransferOwner {
    pub organization_id: String,
    pub principal_id: String,
}

/// What the policy answered, with the ids of the rules that decided it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TransferAnswer {
    Permit { policy_ids: Box<[Box<str>]> },
    Deny { policy_ids: Box<[Box<str>]> },
}

/// The policy could not answer; the caller is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransferPolicyUnavailable;

/// May `caller` write, read or use a transfer that `owner` holds?
pub trait TransferPolicyEvaluator: Send + Sync {
    fn may_use(
        &self,
        caller: &TransferOwner,
        owner: &TransferOwner,
    ) -> Result<TransferAnswer, TransferPolicyUnavailable>;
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
    /// As many transfers are held as the gateway keeps.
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
    owner: TransferOwner,
    size: u64,
    digest: [u8; 32],
    bytes: Vec<u8>,
    stage: Stage,
    touched: Instant,
}

/// Every transfer the gateway holds. One instance, behind one lock, so each
/// step sees what the last one left.
pub struct Transfers {
    held: HashMap<String, Held>,
    policy: Arc<dyn TransferPolicyEvaluator>,
}

impl Transfers {
    pub fn new(policy: Arc<dyn TransferPolicyEvaluator>) -> Self {
        Self {
            held: HashMap::new(),
            policy,
        }
    }

    /// Open a transfer of `size` bytes whose SHA-256 is `digest`.
    pub fn begin(
        &mut self,
        owner: TransferOwner,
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
        self.sweep(now);
        if self.held.len() >= MAX_TRANSFERS {
            return Err(TransferError::Capacity);
        }
        let id = Uuid::new_v4().to_string();
        self.held.insert(
            id.clone(),
            Held {
                owner,
                size,
                digest,
                bytes: Vec::new(),
                stage: Stage::Receiving(Box::default()),
                touched: now,
            },
        );
        Ok(id)
    }

    /// Hold `bytes` the gateway made, complete, for `owner` to read back.
    pub fn hold(
        &mut self,
        owner: TransferOwner,
        bytes: Vec<u8>,
        now: Instant,
    ) -> Result<HeldTransfer, TransferError> {
        let size = bytes.len() as u64;
        if size == 0 {
            return Err(TransferError::Invalid);
        }
        if size > MAX_TRANSFER_BYTES {
            return Err(TransferError::TooLarge);
        }
        self.sweep(now);
        if self.held.len() >= MAX_TRANSFERS {
            return Err(TransferError::Capacity);
        }
        let digest: [u8; 32] = Sha256::digest(&bytes).into();
        let id = Uuid::new_v4().to_string();
        self.held.insert(
            id.clone(),
            Held {
                owner,
                size,
                digest,
                bytes,
                stage: Stage::Complete,
                touched: now,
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
        owner: &TransferOwner,
        id: &str,
        offset: u64,
        data: &[u8],
        last: bool,
        now: Instant,
    ) -> Result<Written, TransferError> {
        if data.len() > MAX_TRANSFER_PART_BYTES || (data.is_empty() && !last) {
            return Err(TransferError::Invalid);
        }
        self.sweep(now);
        let held = self.owned(owner, id)?;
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
        owner: &TransferOwner,
        id: &str,
        offset: u64,
        max_bytes: usize,
        now: Instant,
    ) -> Result<Vec<u8>, TransferError> {
        if max_bytes == 0 || max_bytes > MAX_TRANSFER_PART_BYTES {
            return Err(TransferError::Invalid);
        }
        let bytes = self.complete(owner, id, now)?;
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
    pub fn take(
        &mut self,
        owner: &TransferOwner,
        id: &str,
        now: Instant,
    ) -> Result<Vec<u8>, TransferError> {
        self.complete(owner, id, now)?;
        Ok(self
            .held
            .remove(id)
            .map(|held| held.bytes)
            .unwrap_or_default())
    }

    fn complete(
        &mut self,
        owner: &TransferOwner,
        id: &str,
        now: Instant,
    ) -> Result<&[u8], TransferError> {
        self.sweep(now);
        let held = self.owned(owner, id)?;
        if !matches!(held.stage, Stage::Complete) {
            return Err(TransferError::NotFound);
        }
        held.touched = now;
        Ok(&held.bytes)
    }

    fn owned(&mut self, caller: &TransferOwner, id: &str) -> Result<&mut Held, TransferError> {
        let policy = &self.policy;
        self.held
            .get_mut(id)
            .filter(|held| match policy.may_use(caller, &held.owner) {
                Ok(TransferAnswer::Permit { .. }) => true,
                Ok(TransferAnswer::Deny { policy_ids }) => {
                    tracing::debug!(?policy_ids, "an app transfer was refused to its caller");
                    false
                }
                Err(TransferPolicyUnavailable) => {
                    tracing::warn!("the app transfer policy could not answer");
                    false
                }
            })
            .ok_or(TransferError::NotFound)
    }

    /// End every transfer untouched for [`TRANSFER_IDLE`].
    fn sweep(&mut self, now: Instant) {
        self.held
            .retain(|_, held| now.saturating_duration_since(held.touched) < TRANSFER_IDLE);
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
