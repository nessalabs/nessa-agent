mod epoch;
mod host;
mod placement;

pub use epoch::PlacementEpoch;
pub use host::{alias_allowed, key_for_host, HostName, RouteKey, MAX_HOST_BYTES};
pub use placement::{
    apply, route, CellPlacement, DeploymentPlacement, PlacementSnapshot, PlacementUpdate,
    ReplicaWeight, RouteAddress, RouteDecision, MAX_CELL_REPLICAS,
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
