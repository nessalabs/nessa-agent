#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod outcome;

#[cfg(kani)]
#[path = "outcome_proofs.rs"]
mod outcome_proofs;

pub use outcome::{happened, Does, Failed, Happened, Said};
