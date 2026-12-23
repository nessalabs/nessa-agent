//! Adapters translate outside data and implement application-owned ports.
//! Model metadata and agent execution use separate entry points.
//!
//! ```text
//! model JSON -> model_metadata_json -> application model catalog -> domain
//!
//!         acp::vendors::claude::sessions
//! host -> or acp::vendors::codex::sessions -> acp::sessions -> acp::executions
//!         or acp::vendors::opencode::sessions     |                 |
//!         or acp::vendors::kiro::sessions         |                 |
//!              |                        |                 |
//!              v                        v                 v
//!    provider tool translation     shared runtime   application execution
//!                                                       controller
//!                                                          |
//!                                                          v
//!                                                   domain sessions
//!
//! SessionManager -> session_storage -> leased memory / private snapshot files
//!
//! ACP worker -> tool / permission wire mapping
//!            -> JSON-RPC -> owned process
//!
//! host -> mcp::McpServers -> one connection per configured MCP server
//!            ^                 (domain::mcp_apps values)
//! stand-in --'  (a harness's MCP traffic, forwarded over that connection)
//!    |
//!    v keeps a tools/call's arguments and its result's structuredContent
//! acp::sessions::ForwardedResults <- take -- ACP worker
//!
//! mcp and acp do not name each other: what both say about MCP servers is
//! `nessa_agent_engine::agent_execution::mcp_servers`.
//! ```
//! Arrows show calls and translation, not ownership shared between layers. The
//! vendor `sessions` modules are alternatives, not a chain: a host reaches one
//! of them, and each hands the same shared ACP runtime a profile.
//! Provider profiles supply configuration and tool schemas. Shared ACP owns
//! correlation, deadlines, resume, and cleanup; every deadline is a moment on
//! the injected `clock`. The domain owns invariants.
//! Composition supplies concrete dependencies and the permission audit sink.
//! `harness_process` is the other side of a binding's `HarnessHost`: the
//! process scope an environment supervises for a binding that runs elsewhere.

#[cfg(feature = "acp")]
pub use nessa_acp::{harness_process, workspace_paths};
pub use nessa_agent_engine::{clock, model_metadata_json};
#[cfg(feature = "mcp")]
pub use nessa_mcp_client as mcp;

#[cfg(feature = "acp")]
pub mod acp {
    //! Agent programs over the Agent Client Protocol.
    pub use nessa_acp::{binding, sessions, vendors};
}

#[cfg(feature = "sessions")]
pub mod session_storage {
    //! What a session's saved records say, and the stores that keep them.
    pub use nessa_session_records::{
        physical_record_schema, RecordReadStatus, RecordStreamIdentity, TranscriptCheckpoint,
        TranscriptError, TranscriptFold, TranscriptTransaction, MAX_PHYSICAL_RECORD_PAYLOAD_BYTES,
        MAX_TRANSCRIPT_CHECKPOINT_CHUNK_BYTES,
    };
    #[cfg(feature = "test-support")]
    pub use nessa_session_records::{
        ROLE_COPYING_SESSION_BATCH, UNMARKED_SESSION_BATCH, UNMARKED_SESSION_CHECKPOINT,
    };
    pub use nessa_session_store::*;
}
