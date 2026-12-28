//! Durable command evidence, and what a host and a store implement for it.
//!
//! The engine's coordinators order the effect; these are the receipts they save,
//! the store they save them in and the target they ask.
#![deny(missing_docs)]

mod creation;
mod mutation;
pub use creation::{
    CreationBinding, CreationFailure, CreationFuture, CreationInitializationFailure,
    CreationReceipt, CreationStage, CreationStorage, CreationStorageError, CreationStorageLease,
    CreationTarget, CreationTaskFault,
};
pub use mutation::{
    MutationBinding, MutationFailure, MutationOperation, MutationOutcome, MutationPlan,
    MutationReceipt, MutationStage, MutationTarget,
};
