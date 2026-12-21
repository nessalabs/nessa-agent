#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod generation;
pub mod setup;
pub mod source;
pub mod update;

#[cfg(kani)]
mod generation_proofs;
#[cfg(kani)]
mod setup_proofs;
#[cfg(kani)]
mod source_proofs;
#[cfg(kani)]
mod update_proofs;
