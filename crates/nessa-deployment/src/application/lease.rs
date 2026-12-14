use crate::{Epoch, LeaseTerm, ReplicaId, SlotId, StoreIncarnation};
use async_trait::async_trait;
use std::{fmt, time::Duration};

pub const DEFAULT_LEASE_TTL: Duration = Duration::from_secs(10);

#[async_trait]
pub trait DeploymentLease: Send + Sync + 'static {
    async fn join(&self, slot: &SlotId) -> Result<ReplicaId, LeaseError>;

    async fn acquire(&self, replica: &ReplicaId) -> Result<Option<LeaseGrant>, LeaseError>;

    async fn keep_alive(&self, grant: &LeaseGrant) -> Result<Held, LeaseError>;

    async fn release(&self, grant: &LeaseGrant) -> Result<(), LeaseError>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LeaseGrant {
    pub replica: ReplicaId,
    pub epoch: Epoch,
    pub ttl: Duration,
    pub store: StoreIncarnation,
}

impl LeaseGrant {
    pub fn term(&self) -> LeaseTerm {
        LeaseTerm {
            store: self.store,
            epoch: self.epoch,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Held {
    Yours,
    Expired { overdue: Duration },
    Lost { holder: Option<ReplicaId> },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LeaseError {
    Unavailable(String),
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
