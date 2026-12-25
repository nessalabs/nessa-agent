//! The domain defines model facts, execution concepts, and their invariants.
//! Application code calls these rules; the domain does not call out to other layers.
//! Keeping this boundary pure lets the same rules serve a desktop host or a CLI.
//!
//! ```text
//! infrastructure --> application --> domain
//!                                      |
//!                                      +-- model_metadata --> common
//!                                      +-- effective_capabilities --> common
//!                                      +-- agent_execution
//!                                      +-- mcp_apps --> agent_execution (McpTool)
//!                                      +-- mcp_skills
//! ```
//! Arrows mean "depends on". More domain features belong beside model_metadata.
#![deny(missing_docs)]
// Outside tests, time is read only through nessa_timer::clock and a process is
// started only by a process adapter (clippy.toml; CODING_STANDARDS.md gate 9).
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#[cfg(test)]
extern crate self as nessa_agent_domain;

pub mod common;
pub mod effective_capabilities;
pub mod model_metadata;

pub mod agent_execution;
pub mod mcp_apps;
pub mod mcp_skills;
#[doc(hidden)]
pub mod runner;
