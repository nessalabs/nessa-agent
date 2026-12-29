#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod places;
mod tree;

#[cfg(kani)]
mod places_proofs;

pub use places::{deep_enough, landing};
pub use tree::{Holds, Limits, Node, Place, Refusal, Tree};
