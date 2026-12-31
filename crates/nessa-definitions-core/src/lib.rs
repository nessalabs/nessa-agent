#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod versions;

#[cfg(kani)]
mod versions_proofs;

pub use versions::{Refusal, Versions, MAX_VERSIONS};
