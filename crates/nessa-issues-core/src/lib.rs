#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod lifecycle;
pub mod linked_work;
pub mod tree;
pub mod values;

#[cfg(kani)]
mod lifecycle_proofs;
#[cfg(kani)]
mod linked_work_proofs;
#[cfg(kani)]
mod tree_proofs;
