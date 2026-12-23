//! What became of a message sent to an agent.
//!
//! The one place that decides whether its work is owed. nessa-agent-engine reads
//! saved records as these steps (`saved_turns.rs`) and acts on the answer
//! (`resumption.rs`).
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#![deny(missing_docs)]

pub mod fate;
#[cfg(kani)]
mod fate_proofs;
pub mod messages;
