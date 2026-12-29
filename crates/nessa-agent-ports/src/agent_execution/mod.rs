//! Running an agent, seen from its edges: what a provider, a store or a tool
//! server implements, and what crosses.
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
pub mod search_path;
pub mod sessions;
pub mod subagents;
pub mod tools;
pub mod traces;
