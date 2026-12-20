pub mod epoch;
pub mod host;
pub mod routing;

pub use epoch::PlacementEpoch;
pub use host::{alias_allowed, key_for_host, HostName, RouteKey, RouteKeyCore, MAX_HOST_BYTES};
pub use routing::{
    apply, route, select_weighted_by, select_weighted_index, should_apply_epoch, CellPlacement,
    CellPlacementCore, DeploymentFencing, DeploymentPlacement, DeploymentPlacementCore,
    PlacementSnapshot, PlacementSnapshotCore, PlacementUpdate, PlacementUpdateCore, ReplicaWeight,
    ReplicaWeightCore, RouteAddress, RouteDecision, RouteDecisionCore, MAX_CELL_REPLICAS,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlacementValueError {
    ZeroEpoch,
    EpochExhausted,
    NotAnEpoch,
    NotAHost,
    NotAKey,
    DuplicateReplica,
}

impl std::fmt::Display for PlacementValueError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::ZeroEpoch => "a placement epoch is at least 1",
            Self::EpochExhausted => "the placement epoch has no successor",
            Self::NotAnEpoch => {
                "a placement epoch is a decimal number without a sign or leading zero"
            }
            Self::NotAHost => "a host is lowercase DNS labels joined by dots, at most 253 bytes",
            Self::NotAKey => "a native key is 64 lowercase hexadecimal digits",
            Self::DuplicateReplica => "a cell names each replica once",
        })
    }
}

impl std::error::Error for PlacementValueError {}
