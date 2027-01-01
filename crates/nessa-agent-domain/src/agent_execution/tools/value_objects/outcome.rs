//! Tool outcome classification and bounded tool-name / target-fingerprint validation.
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

/// Exact ASCII byte length of a 64-bit lowercase hexadecimal target fingerprint.
pub const TARGET_FINGERPRINT_BYTES: usize = 16;

/// Whether `name` is non-empty, graphic ASCII, and within [`MAX_TOOL_NAME_BYTES`].
pub fn is_valid_tool_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_TOOL_NAME_BYTES
        && name.bytes().all(|byte| byte.is_ascii_graphic())
}

/// Validate a retained provider tool name against [`MAX_TOOL_NAME_BYTES`] and graphic ASCII.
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

/// Whether `value` is a 64-bit lowercase hexadecimal target fingerprint.
pub fn is_valid_target_fingerprint(value: &str) -> bool {
    value.len() == TARGET_FINGERPRINT_BYTES
        && value
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// Validate a secret-free target fingerprint as 16 lowercase hexadecimal digits.
pub fn validate_target_fingerprint(value: &str) -> Result<(), ExecutionError> {
    if !is_valid_target_fingerprint(value) {
        return Err(ExecutionError::InvalidTargetFingerprint);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent_execution::tools::{ToolCallId, ToolCallUpdate, ToolObservation};

    #[test]
    fn tool_name_outcome_and_target_fingerprint_validate_and_restore_on_rollback() {
        assert_eq!(
            validate_tool_name(""),
            Err(ExecutionError::EmptyValue("tool name"))
        );
        assert_eq!(
            validate_tool_name("bad name"),
            Err(ExecutionError::InvalidToolName)
        );
        assert!(matches!(
            validate_tool_name(&"a".repeat(MAX_TOOL_NAME_BYTES + 1)),
            Err(ExecutionError::ValueTooLong {
                field: "tool name",
                max_bytes: MAX_TOOL_NAME_BYTES,
            })
        ));
        assert!(!is_valid_tool_name(""));
        assert!(!is_valid_tool_name(&"a".repeat(MAX_TOOL_NAME_BYTES + 1)));
        assert!(!is_valid_tool_name("bad name"));
        assert!(is_valid_tool_name("exec_command"));
        assert!(validate_tool_name("exec_command").is_ok());
        assert!(validate_tool_name("nessa/read_transcript").is_ok());

        assert_eq!(
            validate_target_fingerprint("0123456789abcde"),
            Err(ExecutionError::InvalidTargetFingerprint)
        );
        assert_eq!(
            validate_target_fingerprint("0123456789ABCDEF"),
            Err(ExecutionError::InvalidTargetFingerprint)
        );
        assert!(validate_target_fingerprint("0123456789abcdef").is_ok());

        let id = ToolCallId::new("tool").unwrap();
        let bare = || ToolCallUpdate::new(id.clone(), None, None, None, None, None);
        let started = ToolObservation::default().with_update(
            bare()
                .with_tool_name("exec_command")
                .with_target_fingerprint("0123456789abcdef"),
        );
        assert_eq!(started.tool_name(), Some("exec_command"));
        assert_eq!(started.target_fingerprint(), Some("0123456789abcdef"));
        assert_eq!(started.outcome_class(), None);

        let (finished, undo) = started.clone().with_reversible_update(
            bare()
                .with_outcome_class(ToolOutcomeClass::NonZeroExit { code: 2 })
                .with_target_fingerprint("fedcba9876543210"),
        );
        assert_eq!(finished.tool_name(), Some("exec_command"));
        assert_eq!(
            finished.outcome_class(),
            Some(ToolOutcomeClass::NonZeroExit { code: 2 })
        );
        assert_eq!(finished.target_fingerprint(), Some("fedcba9876543210"));
        assert_eq!(
            ToolObservation::default().with_update(finished.as_update(id)),
            finished
        );
        let restored = finished.restored(undo);
        assert_eq!(restored, started);
    }
}
