#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod catalogue;
pub mod generation;
pub mod record;
pub mod setup;
pub mod shipped;
pub mod source;
pub mod source_request;
pub mod update;

#[cfg(kani)]
mod catalogue_proofs;
#[cfg(kani)]
mod generation_proofs;
#[cfg(kani)]
mod record_proofs;
#[cfg(kani)]
mod setup_proofs;
#[cfg(kani)]
mod shipped_proofs;
#[cfg(kani)]
mod source_proofs;
#[cfg(kani)]
mod source_request_proofs;
#[cfg(kani)]
mod update_proofs;
