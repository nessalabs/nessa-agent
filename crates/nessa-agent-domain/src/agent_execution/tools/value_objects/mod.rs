//! Immutable tool identities, sparse updates, observations, and file descriptions.
//! Paths describe provider output; they do not grant filesystem access.
//! ToolContent owns compact text privately; ToolContentView exposes shared
//! inspection while observations account for content and collection storage.
//! McpTool names the MCP server and tool a call went to; it reaches no server.
//! A structured result is content like text, kept as bounded JSON text.
//!
//! ```text
//! ToolCallUpdate --> ToolObservation --> content + locations + MCP identity
//! ```
//!
//! Arrows mean the update produces observed data composed from these values.
mod fingerprint;
mod identity;
/// Whether text is one JSON value; also the one judge of an app's structured
/// context (`prompts::AppModelContext`), so it is shared within the context.
pub(in crate::agent_execution) mod json;
mod mcp;
mod outcome;
mod tool;
#[doc(hidden)]
pub use fingerprint::{
    attach_derived_fingerprint, fingerprint_command_target, fingerprint_keys_target,
    fingerprint_mcp_target, fingerprint_path_target, fingerprint_url_target,
};
pub use identity::ToolCallId;
pub use mcp::{McpTool, MAX_MCP_NAME_BYTES};
pub use outcome::{
    is_valid_target_fingerprint, is_valid_tool_name, validate_target_fingerprint,
    validate_tool_name, ToolOutcomeClass, MAX_TOOL_NAME_BYTES, TARGET_FINGERPRINT_BYTES,
};
#[doc(hidden)]
pub use tool::ToolObservationUndo;
pub use tool::{
    FileLocation, FilePath, McpCallArguments, ToolCallInput, ToolCallUpdate, ToolContent,
    ToolContentView, ToolKind, ToolObservation, ToolStatus, MAX_MCP_ARGUMENTS_BYTES,
    MAX_STRUCTURED_RESULT_BYTES, MAX_TOOL_INPUT_BYTES,
};
