//! What an [`AgentError`] counts as when its turn's fate is decided.
//!
//! This names the fault. Whether the turn is then owed is
//! [`nessa_agent_core::fate`]'s answer.
#![deny(missing_docs)]

use super::{AgentError, AttachmentFailureCode, AttachmentPhase};
use crate::agent_execution::sessions::StorageError;
use nessa_agent_core::fate::{Fault, Faults, Outcome};
use nessa_agent_domain::agent_execution::executions::ExecutionOutcome;

/// A turn's retained result, as its fate reads it.
pub(super) fn outcome(result: &Result<ExecutionOutcome, AgentError>) -> Outcome {
    match result {
        Ok(ExecutionOutcome::Cancelled) => Outcome::Cancelled,
        Ok(_) => Outcome::Finished,
        Err(error) => Outcome::Failed(error.faults()),
    }
}

impl AgentError {
    /// Whether every failure in this error is one a retry can fix, and no
    /// result is known beside it. The error's side of the owed rule alone: a
    /// turn's history decides the rest.
    pub fn leaves_work_owed(&self) -> bool {
        self.faults().can_be_retried()
    }

    /// Whether this error, or one nested in it, is a usage limit.
    pub fn blocks_immediate_resume(&self) -> bool {
        self.faults().is_limit()
    }

    fn faults(&self) -> Faults {
        self.add_to(Faults::NONE, true)
    }

    /// `counts` is whether this error says something about the turn's work,
    /// which it does not when a result is retained beside it.
    fn add_to(&self, faults: Faults, counts: bool) -> Faults {
        let retained = |faults: Faults, result: &Result<ExecutionOutcome, Self>| match result {
            Err(failed) => failed.add_to(faults, counts),
            Ok(_) if counts => faults.beside_a_result(),
            Ok(_) => faults,
        };
        match self {
            Self::ExecutionObservation {
                error,
                execution_result: None,
            } => error.add_to(faults, counts),
            Self::ExecutionObservation {
                error,
                execution_result: Some(result),
            } => retained(error.add_to(faults, false), result),
            Self::StorageAfterExecution {
                execution_result, ..
            } => retained(faults, execution_result),
            Self::MultipleOperationFailures {
                first_error,
                subsequent_error,
            } => subsequent_error.add_to(first_error.add_to(faults, counts), counts),
            Self::OperationAndCleanupFailure {
                operation_error,
                cleanup_error,
            } => cleanup_error.add_to(operation_error.add_to(faults, counts), counts),
            Self::AfterInvocationHooks {
                execution_result, ..
            } => {
                let faults = match execution_result.as_ref() {
                    Err(failed) => failed.add_to(faults, false),
                    Ok(_) => faults,
                };
                faults.and(Fault {
                    retryable: false,
                    limit: false,
                    counts,
                })
            }
            single => faults.and(Fault {
                retryable: single.may_pass(),
                limit: matches!(single, Self::UsageLimitReached(_)),
                counts,
            }),
        }
    }

    /// Whether this one failure may not repeat: the provider or the transport
    /// to it failed, or a passing host failure stopped the turn. A refusal,
    /// invalid input, a sign-in the provider needs, or lost evidence would
    /// repeat the same way.
    fn may_pass(&self) -> bool {
        match self {
            Self::AttachmentUnavailable(AttachmentPhase::Failed(
                AttachmentFailureCode::AgentUnavailable | AttachmentFailureCode::ContextNotRestored,
            )) => false,
            Self::AttachmentUnavailable(phase) => !matches!(
                phase,
                AttachmentPhase::Failed(
                    AttachmentFailureCode::Audit | AttachmentFailureCode::Cleanup
                )
            ),
            Self::AttachmentAuthorizationStale
            | Self::Closed
            | Self::Protocol(_)
            | Self::Provider { .. }
            | Self::Transport(_)
            | Self::AgentExited(_)
            | Self::Deadline
            | Self::StartupDeadline(_)
            | Self::Backpressure => true,
            Self::Storage(error) => matches!(
                error,
                StorageError::Io(_)
                    | StorageError::Store(_)
                    | StorageError::Busy
                    | StorageError::ReadCapacity
            ),
            Self::OutputRetentionLimit
            | Self::DiagnosticLimit
            | Self::Configuration(_)
            | Self::SubmissionConflict
            | Self::SubmissionUnresolved
            | Self::Scheduling(_)
            | Self::StorageDuringClose { .. }
            | Self::StorageInitialization { .. }
            | Self::Unsupported(_)
            | Self::InvalidInput(_)
            | Self::RefusedAfterSave
            | Self::AfterSaveUnavailable
            | Self::UnknownApp(_)
            | Self::ViewChanged
            | Self::UserFile(_)
            | Self::UserImage(_)
            | Self::ImageInputRefused(_)
            | Self::MessageTooLarge { .. }
            | Self::Busy
            | Self::SteeringUnconfirmed
            | Self::ApprovalModeChanged
            | Self::StalePermission
            | Self::AuthenticationRequired { .. }
            | Self::ContextNotRestored { .. }
            | Self::AgentUnavailable
            | Self::UsageLimitReached(_)
            | Self::CleanupUncertain
            | Self::AuditFailure
            | Self::AuditAndCleanupFailure
            | Self::PermissionAnswerDeliveryAndAuditFailure { .. }
            | Self::BeforeInvocationHook(_)
            | Self::AfterInvocationHooks { .. }
            | Self::ExecutionObservation { .. }
            | Self::StorageAfterExecution { .. }
            | Self::MultipleOperationFailures { .. }
            | Self::OperationAndCleanupFailure { .. } => false,
        }
    }
}
