//! ACP transport organized by the behavior it adapts.
//!
//! ```text
//! provider profile -> sessions -> executions worker -> application controller
//!                                      |       |
//!                                      v       v
//!                                    tools  permissions
//!                                      \       /
//!                                       JSON-RPC -> process
//! ```
//! Arrows show calls and data translation. Sessions own attachment and resume;
//! one execution worker serializes commands, observations, and review effects.
//! Tools and permissions translate wire values; they do not own domain rules.
//! The worker also takes, from the open's `sessions::StandInSessions`, the
//! result an MCP stand-in forwarded for a call's completed update
//! (`sessions::forwarded`); acp depends on no MCP module for it.
#![deny(missing_docs)]
// Outside tests, time is read only through nessa_timer::clock and a process is
// started only by a process adapter (clippy.toml; CODING_STANDARDS.md gate 9).
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#[cfg(test)]
extern crate self as nessa_acp;
pub mod binding;
pub(crate) mod executions;
pub mod harness_process;
pub(crate) mod json_rpc;
pub(crate) mod permissions;
pub(crate) mod process;
pub(crate) mod profile;
pub(crate) mod questions;
pub mod sessions;
mod standalone;
pub(crate) mod start_stderr;
pub(crate) mod tools;
pub mod vendors;
pub(crate) mod wire;
pub mod workspace_paths;

pub(crate) use nessa_agent_ports::agent_execution::provider_fields as fields;

// Kept in the shared tests tree, compiled internally for crate-private controls.
#[cfg(all(test, unix))]
#[path = "../tests/acp/mod.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../verification/agents/golden.rs"]
mod golden;
