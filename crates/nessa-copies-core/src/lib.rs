#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod artifact;
pub mod files;
pub mod standing;
pub mod waits;

#[cfg(kani)]
mod files_proofs;
#[cfg(kani)]
mod waits_proofs;
