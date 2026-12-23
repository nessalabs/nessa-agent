//! What became of a message sent to an agent, decided in one place.
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#![deny(missing_docs)]

pub mod fate;
#[cfg(kani)]
mod fate_proofs;
pub mod messages;
