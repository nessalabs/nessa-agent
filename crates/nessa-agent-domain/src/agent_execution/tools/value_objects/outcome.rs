//! Tool outcome classification and bounded tool-name validation.
#![deny(missing_docs)]

use crate::agent_execution::ExecutionError;

/// Classification of how a finished tool call ended, separating governance
/// refusals and stop cancellations from tool and transport faults.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolOutcomeClass {
    /// The tool completed normally.
    Ok,
    /// A person denied the permission request for this tool call.
    DeniedByPerson,
    /// A policy rule, preset, review decline, hook, or deadline denied the call.
    DeniedByPolicy,
    /// The running turn or session was stopped or cancelled before completion.
    CancelledByStop,
    /// The tool or upstream MCP request exceeded its deadline.
    TimedOut,
    /// The command exited with a non-zero status code.
    NonZeroExit {
        /// Process exit code reported by the harness.
        code: i32,
    },
    /// The MCP server connection or transport failed before returning a result.
    McpTransportFailure,
    /// The harness or MCP tool returned an application or execution error.
    ProviderToolError,
}

/// Maximum UTF-8 byte length of a retained provider tool name.
pub const MAX_TOOL_NAME_BYTES: usize = 256;

/// Whether `name` is non-empty, graphic ASCII, and within [`MAX_TOOL_NAME_BYTES`].
pub fn is_valid_tool_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_TOOL_NAME_BYTES
        && name.bytes().all(|byte| byte.is_ascii_graphic())
}

/// Validate a retained provider tool name against [`MAX_TOOL_NAME_BYTES`] and graphic ASCII.
///
/// # Errors
///
/// Returns [`ExecutionError::EmptyValue`] when `name` is empty,
/// [`ExecutionError::ValueTooLong`] when `name` exceeds [`MAX_TOOL_NAME_BYTES`],
/// and [`ExecutionError::InvalidToolName`] when `name` contains whitespace or non-graphic bytes.
pub fn validate_tool_name(name: &str) -> Result<(), ExecutionError> {
    if name.is_empty() {
        return Err(ExecutionError::EmptyValue("tool name"));
    }
    if name.len() > MAX_TOOL_NAME_BYTES {
        return Err(ExecutionError::ValueTooLong {
            field: "tool name",
            max_bytes: MAX_TOOL_NAME_BYTES,
        });
    }
    if !name.bytes().all(|byte| byte.is_ascii_graphic()) {
        return Err(ExecutionError::InvalidToolName);
    }
    Ok(())
}
