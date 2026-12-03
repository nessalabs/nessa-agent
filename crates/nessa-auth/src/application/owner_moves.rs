//! Who owns work changes one move at a time, and never under a write that
//! read the owner it writes under.
//!
//! A write that depends on the owner it read (an issue on a project's
//! board, a conversation made in a channel) takes [`OwnersSteady`]; a move
//! takes [`OwnerMoving`]. Both come only from one [`OwnerMoves`], so the
//! operations that need them cannot be called without holding them.
//!
//! ```text
//! steady() ──▶ read owner ──▶ write under it ──▶ drop   (many at once)
//! moving() ──▶ waits for every steady ──▶ move ──▶ drop (one at a time)
//! ```
use std::sync::Arc;
use tokio::sync::{OwnedRwLockReadGuard, OwnedRwLockWriteGuard, RwLock};

/// The one boundary owner moves and owner-dependent writes are ordered by.
/// Clones share it.
#[derive(Clone, Debug, Default)]
pub struct OwnerMoves(Arc<RwLock<()>>);

/// Held while a write depends on the owner it read: no owner moves until
/// it is dropped.
#[derive(Debug)]
#[must_use = "owners stay steady only while this is held"]
pub struct OwnersSteady {
    _held: OwnedRwLockReadGuard<()>,
}

/// Held while work moves to another owner: no owner-dependent write runs
/// until it is dropped.
#[derive(Debug)]
#[must_use = "a move is ordered only while this is held"]
pub struct OwnerMoving {
    _held: OwnedRwLockWriteGuard<()>,
}

impl OwnerMoves {
    /// Hold owners steady. Take it after any call that may itself hold it,
    /// never around one: a move waiting between the two would wait forever.
    pub async fn steady(&self) -> OwnersSteady {
        OwnersSteady {
            _held: self.0.clone().read_owned().await,
        }
    }

    /// Hold the one owner move.
    pub async fn moving(&self) -> OwnerMoving {
        OwnerMoving {
            _held: self.0.clone().write_owned().await,
        }
    }
}
