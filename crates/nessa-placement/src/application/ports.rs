use crate::{
    DeploymentPlacement, HostName, PlacementEpoch, PlacementSnapshot, PlacementUpdate,
    RouteAddress, RouteKey,
};
use async_trait::async_trait;
use futures_util::stream::BoxStream;
use nessa_deployment_core::{CellId, DeploymentId, SlotId};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PlacementError {
    Unavailable(String),
    Corrupt(String),
    Stale { epoch: PlacementEpoch },
    NotFound,
    Taken,
    Full,
}

impl std::fmt::Display for PlacementError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unavailable(detail) => {
                write!(formatter, "the placement store is unavailable: {detail}")
            }
            Self::Corrupt(detail) => {
                write!(formatter, "the placement store holds a bad value: {detail}")
            }
            Self::Stale { epoch } => write!(formatter, "placement is at epoch {epoch}"),
            Self::NotFound => formatter.write_str("no such placement"),
            Self::Taken => formatter.write_str("the name or key belongs to another deployment"),
            Self::Full => formatter.write_str("the cell holds as many replicas as a cell may"),
        }
    }
}

impl std::error::Error for PlacementError {}

pub type PlacementUpdates = BoxStream<'static, PlacementUpdate>;

#[async_trait]
pub trait PlacementFeed: Send + Sync + 'static {
    async fn snapshot(&self) -> Result<PlacementSnapshot, PlacementError>;

    fn watch(&self) -> PlacementUpdates;

    async fn resolve(
        &self,
        key: &RouteKey,
        at_least: PlacementEpoch,
    ) -> Result<Option<DeploymentPlacement>, PlacementError>;
}

#[async_trait]
pub trait PlacementStore: Send + Sync + 'static {
    async fn replica(
        &self,
        cell: &CellId,
        replica: &SlotId,
        address: &RouteAddress,
        expected: Option<PlacementEpoch>,
    ) -> Result<PlacementEpoch, PlacementError>;

    async fn set_weight(
        &self,
        cell: &CellId,
        replica: &SlotId,
        weight: u16,
        expected: PlacementEpoch,
    ) -> Result<PlacementEpoch, PlacementError>;

    async fn place(
        &self,
        deployment: &DeploymentId,
        cell: &CellId,
        expected: Option<PlacementEpoch>,
    ) -> Result<PlacementEpoch, PlacementError>;

    async fn remove(
        &self,
        deployment: &DeploymentId,
        expected: PlacementEpoch,
    ) -> Result<PlacementEpoch, PlacementError>;

    async fn register_key(
        &self,
        deployment: &DeploymentId,
        public_key: [u8; 32],
    ) -> Result<(), PlacementError>;

    async fn alias(
        &self,
        alias: &HostName,
        deployment: &DeploymentId,
    ) -> Result<(), PlacementError>;
}
