use std::sync::Arc;
use tokio::sync::{OwnedRwLockReadGuard, OwnedRwLockWriteGuard, RwLock};

#[derive(Clone, Debug, Default)]
pub struct OwnerMoves(Arc<RwLock<()>>);

#[derive(Debug)]
#[must_use = "owners stay steady only while this is held"]
pub struct OwnersSteady {
    _held: OwnedRwLockReadGuard<()>,
}

#[derive(Debug)]
#[must_use = "a move is ordered only while this is held"]
pub struct OwnerMoving {
    _held: OwnedRwLockWriteGuard<()>,
}

impl OwnerMoves {
    pub async fn steady(&self) -> OwnersSteady {
        OwnersSteady {
            _held: self.0.clone().read_owned().await,
        }
    }

    pub async fn moving(&self) -> OwnerMoving {
        OwnerMoving {
            _held: self.0.clone().write_owned().await,
        }
    }
}
