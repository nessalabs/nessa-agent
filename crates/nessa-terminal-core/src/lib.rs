#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod record;
pub mod simulation;
mod state;

#[cfg(kani)]
mod record_proofs;
