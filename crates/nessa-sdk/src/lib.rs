//! Reusable agent contracts: model metadata, capability validation, execution domain objects, and injected ports.
//!
//! ```text
//! nessa-sdk ──▶ nessa-acp, nessa-mcp-client, nessa-session-store ──▶ nessa-agent-engine ──▶ nessa-agent-domain
//! ```
//!
//! Arrows mean "depends on". This crate holds no code of its own: it names each
//! part under one roof, and the crates hold the parts.
// Outside tests, time is read only through nessa_timer::clock and a process is
// started only by a process adapter (clippy.toml; CODING_STANDARDS.md gate 9).
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
pub mod infrastructure;

/// Values and rules, without I/O or a runtime.
pub use nessa_agent_domain as domain;

/// The use cases, and the ports the adapters implement.
pub mod application {
    pub use nessa_agent_engine::{agent_execution, dto, model_catalog};
}

pub use nessa_agent_engine::agent_execution::agents::Agent;
