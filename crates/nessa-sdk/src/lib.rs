//! Reusable agent contracts: model metadata, capability validation, execution domain objects, and injected ports.
// Outside tests, time is read only through nessa_timer::clock and a process is
// started only by a process adapter (clippy.toml; CODING_STANDARDS.md gate 9).
#![cfg_attr(not(test), warn(clippy::disallowed_methods, clippy::disallowed_types))]
#[cfg(test)]
extern crate self as nessa_sdk;
pub mod application;
pub mod domain;
pub mod infrastructure;

pub use application::agent_execution::agents::Agent;

#[cfg(test)]
#[path = "../../../verification/agents/golden.rs"]
mod golden;
