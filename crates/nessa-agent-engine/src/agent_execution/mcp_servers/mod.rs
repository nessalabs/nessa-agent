//! What the ACP binding and the MCP client both say about MCP servers: the
//! servers a host configures, the host's grant for one provider open, and what
//! that open's stand-ins forwarded. It sits below both adapters, so neither
//! depends on the other.
//!
//! ```text
//! ACP binding ──▶ mcp_servers ◀── MCP client
//!                   ├── server (StdioMcpServer and why a set is refused)
//!                   ├── stand_ins (the grant of one open)
//!                   ├── forwarded (results and arguments kept for the binding)
//!                   └── structured_result (a structured result, bounded)
//! ```
//!
//! Arrows mean "depends on".
mod forwarded;
mod server;
mod stand_ins;
mod structured_result;
#[doc(hidden)]
pub use forwarded::{attach_arguments, attach_forwarded};
pub use forwarded::{ForwardedResults, MAX_FORWARDED_RESULTS};
pub use server::{
    server_name_unacceptable, McpServerProblem, StdioMcpServer, MAX_MCP_SERVERS,
    MAX_MCP_SERVER_ARGS, MAX_MCP_SERVER_ARG_BYTES, MAX_MCP_SERVER_NAME_BYTES,
};
pub use stand_ins::{StandInGrant, StandInGrants, StandInSessions};
#[doc(hidden)]
pub use structured_result::{structured_result, STRUCTURED_RESULT_OMITTED};
