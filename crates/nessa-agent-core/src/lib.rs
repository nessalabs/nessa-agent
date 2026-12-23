//! What became of a message sent to an agent.
//!
//! Nothing in production reads this yet: nessa-agent-engine's `resumption.rs` decides, and
//! a comparison in its tests holds the two to the same answers.
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#![deny(missing_docs)]

pub mod fate;
#[cfg(kani)]
mod fate_proofs;
pub mod messages;
