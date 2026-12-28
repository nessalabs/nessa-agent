//! What only the engine's runner may make.
//!
//! These constructors state that the runner did something, so a host must not
//! reach them. The engine is another crate, so they cannot be private;
//! `nessa-sdk` leaves this module out of what it re-exports instead.
use crate::agent_execution::{
    executions::ExecutionId,
    permissions::{CustomPermissionCancellationReason, PermissionId, RefusalOutcome},
    sessions::ExecutionSessionId,
    ExecutionError,
};

/// The withdrawal the runner records for a hook refusal of `review` in
/// `execution` of `session` with `outcome`. It can withdraw only that review.
pub fn hook_refusal(
    session: &ExecutionSessionId,
    execution: &ExecutionId,
    review: &PermissionId,
    outcome: RefusalOutcome,
    explanation: impl Into<String>,
) -> Result<CustomPermissionCancellationReason, ExecutionError> {
    CustomPermissionCancellationReason::hook_refusal(
        session,
        execution,
        review,
        outcome,
        explanation,
    )
}
