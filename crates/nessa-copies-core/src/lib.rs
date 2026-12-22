#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod files;

#[cfg(kani)]
mod files_proofs;
