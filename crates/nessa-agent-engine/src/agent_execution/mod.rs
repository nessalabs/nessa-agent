//! Agent coordinates invocation through provider, session storage, and hook ports.
//! Domain aggregates retain live execution invariants; application snapshots retain
//! submitted input and observations without replaying provider work.
//!
//! ```text
//! caller -> Agent -> SessionManager -> SessionStorage
//!              |-> AgentProvider -> provider controls and observations
//!              |-> InvocationHooks
//! adapter -> ExecutionController -> domain session
//! adapter -> ExecutionAudit
//! caller -> subagents::OwnershipCoordinator -> ordinary child Agent
//! ACP worker -> traces::TraceRecorder -> traces::LocalTraceStore
//! ```
//! Arrows show calls. Authentication stays with the host; mandatory permission
//! audit remains separate from session snapshots and optional UI subscribers.
//! The ownership coordinator records parent and child lifetimes. Each child
//! Agent still schedules only its own conversation.

pub mod agents;
pub mod commands;
pub mod executions;
pub mod hooks;
pub mod sessions;
pub mod subagents;

#[doc(hidden)]
pub use nessa_agent_ports::agent_execution::{caller_wake, provider_fields};
pub use nessa_agent_ports::agent_execution::{mcp_servers, permissions, providers, tools, traces};
