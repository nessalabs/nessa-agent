//! An MCP client that holds one connection per configured server for each
//! harness session (ADR 344): it lists tools with their MCP Apps UI, reads
//! `ui://` resources, and serves the stand-in that forwards a harness's
//! traffic over that same connection, so an agent and its app share one
//! upstream session and no two harness sessions share one.
//!
//! ```text
//! McpServers ──open(server, McpOwner) / open_as(admitted, McpOwner)──▶ McpSession: server process ─ Connection
//!     ├── configured / replace (the live set, read at each opening)
//!     ├── open_once(launch) ──▶ McpSession of no SDK session (a host's look at a server)
//!     │                                    ├── list_tools / list_tool_pages / read_ui_resource
//!     │                                    └── serve(harness pipes) ──▶ stand_in
//!     │                                          └── record ──▶ acp::sessions::ForwardedResults (the grant's)
//!     ├── tool_ui (an SDK session's own newest session of the server)
//!     ├── listed_tool / call_tool / read_app_resource (an MCP App's calls, on that session)
//!     └── McpOwner::revoke (a grant's sessions closed, none opened under it after)
//!
//! Connection: framing (bounded newline JSON-RPC) ─ wire (MCP JSON → domain)
//! Remote: HttpExchange (injected) ─ HttpSession (owned JSON/SSE bodies and recovery) ─ the same Connection
//! RecoveryReady / captured peer reply ──bounded FIFO with control reserve──▶ HTTP writer
//! HttpSession owns binding claims and the shared authorized modern POST policy.
//! ExperimentalEventsPoll ──direct, caller-driven 2026-07-28 requests──▶ HttpExchange
//!   └── one selected event and in-memory cursor, without a harness connection
//! A panicked HTTP writer settles that outcome, records ServerGone, then logs
//! the marker on a thread the session runtime does not run. A reply reader,
//! legacy stream, server stream, or recovery panic records that same end, then
//! logs its marker on that same kind of thread. A recovery completion the
//! writer drops waits for the settlement, outside the recovery deadline,
//! before choosing an end cause. Request and response debug output keeps
//! scheme, host, an explicit port, header names, and a body length. An
//! adapter's own panic string is the host app's responsibility.
//! Its watch joins a panic that still fails the task and asks that same owner.
//! The marker is logged off that joined task and off the session runtime.
//! Shutdown releases a claimed session id even when DELETE panics.
//! ```
//!
//! Arrows are calls. `McpServers` owns the configured set, which a host
//! replaces while sessions are open, and the open sessions, and refuses new
//! ones once stopped; each is owned by an SDK session (a conversation's) and the
//! host's grant for that open ([`McpOwner`]) — or, opened once, by no SDK
//! session and no grant, only its handles; an `McpSession` owns one
//! process (its process group) and its connection, closed when its harness
//! session ends or its grant is revoked; `Connection` owns
//! request ids, answers, cancellation and the end of a connection; `stand_in`
//! owns what a harness sees, and keeps a forwarded `tools/call`'s arguments
//! and its result's `structuredContent` in the grant's store for the ACP
//! worker to attach;
//! `process` launching and stopping; `wire` the
//! shapes; `skills` reads a server's skills and checks each file against its
//! manifest (what Nessa's own servers answer is `nessa-mcp-protocol`'s), and the domain (`domain::mcp_apps`) the values and their bounds.
//! The states and orderings are tabled in `docs/design/mcp-connections.md`.
//!
//! What is verified where: the protocol and the lifecycle against in-process
//! fixture servers on a manual clock, and launching, isolation between
//! sessions, exit, stopping a process group and the shared session against a
//! real fixture process (`tests/mcp/`). A server's standard
//! error goes to this process's, unread.
#![deny(missing_docs)]
// Outside tests, time is read only through nessa_timer::clock and a process is
// started only by a process adapter (clippy.toml; CODING_STANDARDS.md gate 9).
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#![deny(missing_docs)]
#[cfg(test)]
extern crate self as nessa_mcp_client;

mod connection;
mod events;
pub(crate) mod framing;
mod http;
mod ports;
mod process;
mod servers;
mod skills;
mod sse;
mod stand_in;
mod wire;

pub use events::{
    ExperimentalEvent, ExperimentalEventsBatch, ExperimentalEventsError, ExperimentalEventsPoll,
};
pub use http::SessionClaims;
pub use nessa_agent_ports::agent_execution::mcp_servers::{
    configuration_problem, reaches_server, Bearer, CallGate, HeaderWait, HttpBody, HttpChunks,
    HttpExchange, HttpFailure, HttpMethod, HttpRequest, HttpResponse, ListedPages, McpConfigured,
    McpDeclaredUis, McpError, McpInput, McpOnceOpener, McpOpener, McpOutput, McpOverStreams,
    McpOwner, McpServerLaunch, McpServerSet, McpSessionCalls, NoAuthorization, OpenMcpSession,
    RemoteAuthorization, RemoteMcpServer, RemoteMcpUrl, RemoteUrlProblem, INITIALIZE_TIMEOUT,
    MAX_MCP_ENVIRONMENT_NAME_BYTES, MCP_SESSION_VARIABLE, REFUSED_BY_GATE, REQUEST_TIMEOUT,
};
pub use nessa_mcp_protocol::{
    answered_protocol_version, NEWEST_INITIALIZE_VERSION, PROTOCOL_VERSIONS,
};
pub use servers::{McpServers, McpSession, MAX_TOOLS, MAX_TOOL_PAGES};
pub use skills::VerifiedSkillFile;

#[cfg(all(test, unix))]
#[path = "../tests/mcp/mod.rs"]
mod tests;
