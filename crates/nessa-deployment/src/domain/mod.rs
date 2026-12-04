mod epoch;
mod error;
mod label;
mod replica;

pub use epoch::Epoch;
pub use error::IdentityError;
pub use label::{CellId, DeploymentId, SlotId, MAX_LABEL_BYTES};
pub use replica::{Incarnation, ReplicaId};
