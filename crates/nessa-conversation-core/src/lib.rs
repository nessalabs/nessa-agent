//! Pure conversation decisions shared by the service and its proofs.
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#![deny(missing_docs)]

pub mod selection;
#[cfg(kani)]
mod selection_proofs;
