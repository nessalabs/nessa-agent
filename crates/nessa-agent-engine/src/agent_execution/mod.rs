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
#[doc(hidden)]
pub mod caller_wake;
pub mod commands;
pub mod executions;
pub mod hooks;
pub mod mcp_servers;
pub mod permissions;
#[doc(hidden)]
pub mod provider_fields;
pub mod providers;
pub mod sessions;
pub mod subagents;
pub mod tools;
pub mod traces;
