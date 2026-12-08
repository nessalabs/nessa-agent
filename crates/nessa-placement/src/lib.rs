#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod application;
pub mod domain;
pub mod infrastructure;

pub use domain::{
    alias_allowed, apply, key_for_host, route, CellPlacement, DeploymentPlacement, HostName,
    PlacementEpoch, PlacementSnapshot, PlacementUpdate, PlacementValueError, ReplicaWeight,
    RouteAddress, RouteDecision, RouteKey, MAX_CELL_REPLICAS, MAX_HOST_BYTES,
};
