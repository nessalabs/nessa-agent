//! The agent runtime other programs embed.
//!
//! ```text
//! nessa-sdk ──▶ nessa-agent-engine ───────────────────────────────┐
//!     └───────▶ nessa-acp, nessa-mcp-client, nessa-session-store ──┴──▶ nessa-agent-ports ──▶ nessa-agent-domain
//!     └───────▶ nessa-session-records, which nessa-session-store uses too ──▶ nessa-agent-ports
//!                    nessa-mcp-client ──▶ nessa-mcp-protocol ──▶ nessa-agent-domain
//! ```
//!
//! Arrows mean "depends on". A program that runs an agent needs the names at the
//! root: [`AgentBuilder`] puts one together, and [`Agent`], [`Turn`] and
//! [`Reviews`] are what it holds.
//!
//! Each module is a topic for a host that brings parts of its own. It joins what
//! the crates below say about the topic, so a caller never needs to know which of
//! them holds a name. The builder is the only code this crate has.
//!
//! What only the engine may make, because it states that the engine did
//! something, is not here:
//! ```compile_fail
//! use nessa_sdk::runner;
//! ```
//! ```compile_fail
//! use nessa_sdk::providers::ProviderSessionControls;
//! ```
// Outside tests, time is read only through nessa_timer::clock and a process is
// started only by a process adapter (clippy.toml; CODING_STANDARDS.md gate 9).
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

#[cfg(all(feature = "acp", feature = "sessions"))]
mod adapters;
#[cfg(all(feature = "acp", feature = "sessions"))]
mod builder;

#[cfg(all(feature = "acp", feature = "sessions"))]
pub use adapters::{vendors::*, AgentProgram};
#[cfg(all(feature = "acp", feature = "sessions"))]
pub use builder::AgentBuilder;
pub use nessa_agent_domain::agent_execution::executions::ExecutionOutcome;
pub use nessa_agent_domain::model_metadata::value_objects::{EffortLevel, EffortLevels};
pub use nessa_agent_engine::handles::*;
pub use nessa_agent_ports::agent_execution::providers::ApprovalMode;

/// For a host: opening, attaching and closing an agent, and what its queue answers.
pub mod agents {
    pub use nessa_agent_engine::agent_execution::agents::*;
}

/// For a host: files an agent hands over.
pub mod artifacts {
    pub use nessa_agent_domain::agent_execution::artifacts::*;
}

/// For a host: creating and changing a session once, however often it is asked.
pub mod commands {
    pub use nessa_agent_engine::agent_execution::commands::*;
}

/// For a host: one turn, from its submission to its outcome.
pub mod executions {
    pub use nessa_agent_domain::agent_execution::{executions::*, ExecutionError};
    pub use nessa_agent_engine::agent_execution::executions::*;
}

/// For a host: watching a turn and refusing its tool calls.
pub mod hooks {
    pub use nessa_agent_engine::agent_execution::hooks::*;
}

/// For a host: what an agent's program may reach while it runs.
pub mod leases {
    pub use nessa_agent_domain::agent_execution::leases::*;
}

/// For a host: the values of MCP apps.
pub mod mcp_apps {
    pub use nessa_agent_domain::mcp_apps::*;
}

/// For a host: what an agent asks of MCP servers, whoever answers.
pub mod mcp_servers {
    pub use nessa_agent_ports::agent_execution::mcp_servers::*;
}

/// For a host: skills that MCP servers publish.
pub mod mcp_skills {
    pub use nessa_agent_domain::mcp_skills::*;
}

/// For a host: models, their limits, and the catalog that lists them.
pub mod models {
    pub use nessa_agent_domain::{
        effective_capabilities::value_objects::*,
        model_metadata::{aggregates::*, entities::*, value_objects::*, MetadataError},
    };
    pub use nessa_agent_ports::{dto::*, model_catalog::*, model_metadata_json::*};
}

/// For a host: what an agent may do, and asking a person.
pub mod permissions {
    pub use nessa_agent_domain::agent_execution::permissions::*;
    pub use nessa_agent_ports::agent_execution::permissions::*;
}

/// For a host: what is sent to an agent.
pub mod prompts {
    pub use nessa_agent_domain::agent_execution::prompts::*;
}

/// For a host: the port an agent program implements.
pub mod providers {
    pub use nessa_agent_ports::agent_execution::providers::*;
}

/// For a host: questions an agent asks a person.
pub mod questions {
    pub use nessa_agent_domain::agent_execution::questions::*;
}

/// For a host: a session's history, and the port its storage implements.
pub mod sessions {
    pub use nessa_agent_domain::agent_execution::sessions::*;
    pub use nessa_agent_engine::agent_execution::sessions::*;
}

/// For a host: agents that start agents.
pub mod subagents {
    pub use nessa_agent_domain::agent_execution::subagents::*;
    pub use nessa_agent_engine::agent_execution::subagents::*;
}

/// For a host: the tools an agent calls, and what they answer.
pub mod tools {
    pub use nessa_agent_domain::agent_execution::tools::*;
    pub use nessa_agent_ports::agent_execution::tools::*;
}

/// For a host: the port that records what a turn did and how long it took.
pub mod traces {
    pub use nessa_agent_ports::agent_execution::traces::*;
}

/// For a host: dates, addresses, digests and media types.
pub mod values {
    pub use nessa_agent_domain::common::value_objects::*;
}

/// For a host: the time every deadline is a moment on.
pub mod clock {
    pub use nessa_agent_ports::clock::*;
}

/// For a host: what it attached to its caller, kept by work the engine starts itself.
pub mod host_context {
    pub use nessa_agent_ports::host_context::*;
}

/// For a host: agent programs over the Agent Client Protocol.
#[cfg(feature = "acp")]
pub mod acp {
    pub use nessa_acp::{binding, sessions, vendors};
}

/// For a host: the process scope it supervises for an agent program that runs elsewhere.
#[cfg(feature = "acp")]
pub mod harness_process {
    pub use nessa_acp::harness_process::*;
}

/// For a host: the folders an agent program may use.
#[cfg(feature = "acp")]
pub mod workspace_paths {
    pub use nessa_acp::workspace_paths::*;
}

/// For a host: the MCP client.
#[cfg(feature = "mcp")]
pub mod mcp {
    pub use nessa_mcp_client::*;
}

/// For a host: what a session's saved records say, and the stores that keep them.
#[cfg(feature = "sessions")]
pub mod session_storage {
    pub use nessa_session_records::{
        physical_record_schema, CommittedChanges, OpenRecordStream, RecordReadStatus,
        RecordStreamFuture, RecordStreamIdentity, RecordStreams, TranscriptCheckpoint,
        TranscriptError, TranscriptFold, TranscriptTransaction, MAX_PHYSICAL_RECORD_PAYLOAD_BYTES,
        MAX_TRANSCRIPT_CHECKPOINT_CHUNK_BYTES,
    };
    #[cfg(feature = "test-support")]
    pub use nessa_session_records::{
        ROLE_COPYING_SESSION_BATCH, UNMARKED_SESSION_BATCH, UNMARKED_SESSION_CHECKPOINT,
    };
    pub use nessa_session_store::*;
}
