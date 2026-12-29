#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod admission;
pub mod binary_sync;
pub mod edits;
pub mod shard_ring;
pub mod version_ledger;
pub mod version_timer;

#[cfg(kani)]
mod admission_proofs;
#[cfg(kani)]
mod version_ledger_proofs;
#[cfg(kani)]
mod version_timer_proofs;
