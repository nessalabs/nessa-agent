#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod address;
pub mod egress;
pub mod epoch;
pub mod error;
pub mod initiator;
pub mod label;
pub mod lease;
pub mod placement;
pub mod replica;
pub mod revision;
pub mod term;

#[cfg(kani)]
mod epoch_proofs;
#[cfg(kani)]
mod lease_proofs;
#[cfg(kani)]
mod placement_proofs;

pub use address::{RelayAddress, MAX_ADDRESS_BYTES};
pub use egress::EgressEndpoint;
pub use epoch::{Epoch, Fenced};
pub use error::IdentityError;
pub use initiator::Initiator;
pub use label::{CellId, DeploymentId, SlotId, MAX_LABEL_BYTES};
pub use lease::{trusted_ttl, LeaseBelief, LeaseHolderCore, LeaseKeepAlive, LeaseStateCore};
pub use replica::{Incarnation, ReplicaId, ReplicaIdCore};
pub use revision::{Applied, Revision};
pub use term::{LeaseTerm, StoreIncarnation};
