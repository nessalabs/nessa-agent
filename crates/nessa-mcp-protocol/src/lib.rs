//! The parts of MCP that a server and a client both need to agree on, without
//! any I/O: which protocol revision an `initialize` is answered with, and how a
//! server answers the skills methods.
//!
//! ```text
//! our MCP servers ──▶ nessa-sdk ──▶ nessa-mcp-client ──▶ nessa-mcp-protocol ──▶ nessa-agent-domain
//! ```
//!
//! Arrows mean "depends on". Our MCP servers are the built-in ones in
//! nessa-conversation, `nessa mcp` in nessa-gateway and nessa-github-provider.
//! The client uses the revisions, the servers all of it. Talking to a server is `nessa-mcp-client`'s.
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#![deny(missing_docs)]

mod skills;
mod versions;

pub use skills::{handle_skill_method, insert_server_skills_capabilities};
pub use versions::{answered_protocol_version, NEWEST_INITIALIZE_VERSION, PROTOCOL_VERSIONS};
