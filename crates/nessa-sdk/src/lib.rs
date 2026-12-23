//! Reusable agent contracts: model metadata, capability validation, execution domain objects, and injected ports.
//!
//! ```text
//! nessa-sdk ──▶ nessa-agent-engine ───────────────────────────────┐
//!     └───────▶ nessa-acp, nessa-mcp-client, nessa-session-store ──┴──▶ nessa-agent-ports ──▶ nessa-agent-domain
//!     └───────▶ nessa-session-records, which nessa-session-store uses too ──▶ nessa-agent-ports
//!                    nessa-mcp-client ──▶ nessa-mcp-protocol ──▶ nessa-agent-domain
//! ```
//!
//! Arrows mean "depends on". This crate holds no code of its own: it names each
//! part under one roof, and the crates hold the parts.
// Outside tests, time is read only through nessa_timer::clock and a process is
// started only by a process adapter (clippy.toml; CODING_STANDARDS.md gate 9).
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
pub mod infrastructure;

/// Values and rules, without I/O or a runtime.
///
/// The constructors only the engine's runner may use are not here:
/// ```compile_fail
/// use nessa_sdk::domain::runner;
/// ```
pub mod domain {
    pub use nessa_agent_domain::{
        agent_execution, common, effective_capabilities, mcp_apps, mcp_skills, model_metadata,
    };
}

/// The use cases, and the ports the adapters implement.
///
/// What states that the engine did something is not here:
/// ```compile_fail
/// use nessa_sdk::application::runner;
/// ```
/// ```compile_fail
/// use nessa_sdk::application::agent_execution::providers::ProviderSessionControls;
/// ```
pub mod application {
    pub use nessa_agent_engine::{agent_execution, dto, model_catalog};
}

pub use nessa_agent_engine::agent_execution::agents::Agent;
