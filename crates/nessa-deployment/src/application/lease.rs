use crate::{Epoch, ReplicaId, SlotId};
use async_trait::async_trait;
use std::{fmt, time::Duration};

/// The lease one process holds to lead an organization's deployment.
///
/// The lease store keeps the holder, the epoch and a deadline that it measures
/// itself. The core never compares clock readings with the store: it asks, and
/// the store answers "still yours at epoch N" or not. How the deadline is kept
/// (a row update, a held session, a lock) is the adapter's business.
///
/// Rules every adapter keeps (checked by [`contract_tests`](super::contract_tests)):
/// - each epoch is granted to one replica only, and epochs only go up;
/// - `acquire` succeeds only when no deadline is running, and bumps the epoch,
///   so a restarted replica (a new incarnation) leads only at a new epoch;
/// - `keep_alive` and `release` act only for the grant's own epoch and replica.
#[async_trait]
pub trait DeploymentLease: Send + Sync + 'static {
    /// Record that a process started in `slot`. The store hands out the
    /// slot's next incarnation, so two starts of one slot never share one.
    async fn join(&self, slot: &SlotId) -> Result<ReplicaId, LeaseError>;

    /// Take the lease at the next epoch if nobody holds it, or `None` while
    /// another replica's deadline is still running.
    async fn acquire(&self, replica: &ReplicaId) -> Result<Option<LeaseGrant>, LeaseError>;

    /// Push the deadline out, but only for this grant's epoch and replica.
    async fn keep_alive(&self, grant: &LeaseGrant) -> Result<Held, LeaseError>;

    /// Give the lease up so the next replica need not wait for the deadline.
    /// Releasing a grant that is no longer held does nothing.
    async fn release(&self, grant: &LeaseGrant) -> Result<(), LeaseError>;
}

/// What the store gave: this replica leads at `epoch` for at least `ttl` from
/// the moment the request was sent, unless a keep-alive says otherwise.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LeaseGrant {
    pub replica: ReplicaId,
    pub epoch: Epoch,
    pub ttl: Duration,
}

/// The store's answer to a keep-alive.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Held {
    /// The deadline moved out by the lease's time to live.
    Yours,
    /// Another epoch holds it, or the deadline already passed. Never again
    /// `Yours` for this grant.
    Lost,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LeaseError {
    /// The store could not be reached or failed; the answer is unknown.
    Unavailable(String),
    /// The store holds something this code cannot read.
    Corrupt(String),
}

impl fmt::Display for LeaseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable(detail) => write!(formatter, "lease store unavailable: {detail}"),
            Self::Corrupt(detail) => write!(formatter, "lease store corrupt: {detail}"),
        }
    }
}

impl std::error::Error for LeaseError {}
