//! What the ACP binding, the MCP client and the host all say about MCP
//! servers: the servers a host configures, the host's grant for one provider
//! open, what that open's stand-ins forwarded, and the ports a host calls the
//! client through. It sits below both adapters, so neither depends on the
//! other and a host names neither.
//!
//! ```text
//! ACP binding ──▶ mcp_servers ◀── MCP client (implements ports)
//!                      ▲
//!                      └── host (calls ports)
//!                   ├── server (StdioMcpServer and why a set is refused)
//!                   ├── stand_ins (the grant of one open)
//!                   ├── forwarded (results and arguments kept for the binding)
//!                   ├── structured_result (a structured result, bounded)
//!                   ├── launch, remote (what a server is started with or reached at)
//!                   ├── gate (what a host asks before each request)
//!                   ├── owner (whose a session is, and the grant that ends it)
//!                   ├── ports (what a host asks of the client, by need)
//!                   ├── authorization, http_exchange (ports a remote session calls)
//!                   └── error, listed (what a caller of the client is told)
//! ```
//!
//! Arrows mean "depends on".
mod authorization;
mod error;
#[cfg(feature = "test-support")]
pub mod fake;
mod forwarded;
mod gate;
mod http_exchange;
mod launch;
mod listed;
mod owner;
mod ports;
mod remote;
mod server;
mod stand_ins;
mod structured_result;
pub use authorization::{Bearer, NoAuthorization, RemoteAuthorization};
pub use error::McpError;
#[doc(hidden)]
pub use forwarded::{attach_arguments, attach_forwarded, attach_outcome};
pub use forwarded::{ForwardedResults, MAX_FORWARDED_RESULTS};
pub use gate::{reaches_server, CallGate, REFUSED_BY_GATE};
pub use http_exchange::{
    BodyRead, HeaderWait, HttpBody, HttpChunks, HttpExchange, HttpFailure, HttpMethod, HttpRequest,
    HttpResponse,
};
pub use launch::{
    configuration_problem, McpServerLaunch, MAX_MCP_ENVIRONMENT_NAME_BYTES, MCP_SESSION_VARIABLE,
};
pub use listed::ListedPages;
pub use owner::{GrantedSession, McpOwner};
pub use ports::{
    McpConfigured, McpDeclaredUis, McpInput, McpOnceOpener, McpOpener, McpOutput, McpOverStreams,
    McpServerSet, McpSessionCalls, OpenMcpSession, INITIALIZE_TIMEOUT, REQUEST_TIMEOUT,
};
pub use remote::{RemoteMcpServer, RemoteMcpUrl, RemoteUrlProblem};
pub use server::{
    server_name_unacceptable, McpServerProblem, StdioMcpServer, MAX_MCP_SERVERS,
    MAX_MCP_SERVER_ARGS, MAX_MCP_SERVER_ARG_BYTES, MAX_MCP_SERVER_NAME_BYTES,
};
pub use stand_ins::{StandInGrant, StandInGrants, StandInSessions};
#[doc(hidden)]
pub use structured_result::{structured_result, STRUCTURED_RESULT_OMITTED};
