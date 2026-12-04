#![cfg_attr(not(test), warn(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod application;
pub mod domain;
pub mod infrastructure;

pub use domain::{
    CellId, DeploymentId, Epoch, IdentityError, Incarnation, ReplicaId, SlotId, MAX_LABEL_BYTES,
};
