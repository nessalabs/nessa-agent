//! Owns process attachment, configuration, close, and automatic resume.
//!
//! ```text
//! profile + AcpConfig -> binding -> execution worker
//!                         |
//!                    application ProviderSession
//!                         |
//!                    cleanup -> retained process or pre-start directory
//! ```
//! Arrows show construction. The stable client replaces a cleaned-up connection;
//! only a successful provider resume restores the same context. Unreported idle
//! failures are surfaced before replacement; old readers drain their correlated
//! evidence without replaying an already-reported failure into a new invocation.
//! Failed startup and live teardown retain uncertain resource ownership for
//! cleanup retry; confirmation cannot erase a separately failed audit delivery.
//! Losing the final recovery handle transfers the resource to a physical cleanup
//! supervisor, including when an opening caller disappears. `events` is the one
//! public reader of every process generation in turn. `deletion` opens a
//! connection of its own, never resuming the session it asks the agent to
//! delete. `thought_level` reads the reasoning effort option an agent
//! advertises, whatever it calls it. `stand_ins` holds the host's grant for
//! one open, whose environment every MCP server process of that open gets;
//! `forwarded` holds the results that open's stand-ins forwarded, and the
//! arguments kept when each call was accepted, and attaches each to the
//! call it answers.
pub(crate) mod binding;
pub(crate) mod cleanup;
mod config;
pub(crate) mod configuration;
pub(crate) mod deletion;
mod events;
pub(crate) mod identity;
pub(crate) mod thought_level;
pub use config::{AcpConfig, McpServerList, McpServerSource, ProviderSettings};
pub use nessa_agent_ports::agent_execution::{
    mcp_servers::{
        server_name_unacceptable, ForwardedResults, McpServerProblem, StandInGrant, StandInGrants,
        StandInSessions, StdioMcpServer, MAX_FORWARDED_RESULTS, MAX_MCP_SERVERS,
        MAX_MCP_SERVER_ARGS, MAX_MCP_SERVER_ARG_BYTES, MAX_MCP_SERVER_NAME_BYTES,
    },
    providers::{OpenCredentialSource, OpenCredentials},
};
