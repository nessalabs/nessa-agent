#![cfg_attr(not(test), warn(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod application;
pub mod domain;
pub mod infrastructure;

pub use domain::{
    CellId, DeploymentId, EgressEndpoint, Epoch, Fenced, IdentityError, Incarnation, LeaseTerm,
    RelayAddress, ReplicaId, SlotId, StoreIncarnation, MAX_ADDRESS_BYTES, MAX_LABEL_BYTES,
};
