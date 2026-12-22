#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod admission;
pub mod edits;
pub mod saved_log;
pub mod version_timer;

#[cfg(kani)]
mod admission_proofs;
#[cfg(kani)]
mod saved_log_proofs;
#[cfg(kani)]
mod version_timer_proofs;
