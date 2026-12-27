//! The gateway's MCP servers (ADR 344). Everything but the HTTP route an MCP
//! App redeems its resource tickets at lives in `nessa-mcp-servers` (domain
//! and use cases) and `nessa-conversation-local` (infrastructure).
pub use nessa_mcp_servers::{application, domain};
pub mod entrypoint;
