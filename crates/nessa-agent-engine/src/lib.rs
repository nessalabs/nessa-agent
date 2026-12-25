//! Runs an agent: turns, the queue, reviews, recovery and child agents, through
//! the ports in nessa-agent-ports.
//!
//! ```text
//! caller -> handles::Agent -> the runner in agent_execution::agents -> injected provider
//!                    |-> sessions::SessionManager -> injected storage
//!                    |-> hooks
//! caller -> agent_execution::subagents::OwnershipCoordinator -> child Agent
//! ```
//! Arrows show calls. This crate coordinates and decides when; what crosses to
//! an adapter, and the rules saved history keeps, are the ports'. Those are
//! offered here under the same paths, so a host names one crate. No adapter
//! depends on this crate.
#![deny(missing_docs)]
// Outside tests, time is read only through nessa_timer::clock and a process is
// started only by a process adapter (clippy.toml; CODING_STANDARDS.md gate 9).
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#[cfg(test)]
extern crate self as nessa_agent_engine;

pub mod agent_execution;
pub mod handles;
#[doc(hidden)]
pub use nessa_agent_ports::bounded_json;
pub use nessa_agent_ports::{clock, dto, host_context, model_catalog, model_metadata_json};

#[cfg(test)]
#[path = "../tests/application/mod.rs"]
mod application;
#[cfg(test)]
#[path = "../../../scripts/rust-test-support/subprocess.rs"]
mod subprocess;
