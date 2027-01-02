//! Tracks tools observed during an execution without executing them. Sparse updates
//! become immutable observations through the identity-bearing tool entity.
//!
//! ```text
//! ToolCallUpdate --> ToolCall --> ToolObservation
//! ```
//!
//! Arrows mean applying an update and exposing the resulting observation.
pub mod entities;
pub mod value_objects;
pub use entities::ToolCall;
#[doc(hidden)]
pub use value_objects::ToolObservationUndo;
pub use value_objects::{
    is_valid_tool_name, validate_tool_name, FileLocation, FilePath, McpCallArguments, McpTool,
    ToolCallId, ToolCallInput, ToolCallUpdate, ToolContent, ToolContentView, ToolKind,
    ToolObservation, ToolOutcomeClass, ToolStatus, MAX_MCP_ARGUMENTS_BYTES, MAX_MCP_NAME_BYTES,
    MAX_STRUCTURED_RESULT_BYTES, MAX_TOOL_INPUT_BYTES, MAX_TOOL_NAME_BYTES,
};
