use nessa_agent_core::fate::{Fault, Faults, Outcome};
use nessa_agent_domain::agent_execution::executions::{ExecutionOutcome, SchedulingError};
use nessa_agent_engine::agent_execution::{
    agents::{
        AgentError, AgentExit, AgentStartupContext, AgentStartupPhase, AgentStartupStep,
        AttachmentFailureCode, AttachmentPhase, UsageLimit, UsageLimitKind, UsageLimitProvider,
    },
    hooks::{HookError, HookFailure},
    providers::{CloseOutcome, ImageInputRefusal, UserFileError, UserImageError},
    sessions::{StorageError, UnknownApp},
};

pub(super) type Settled = Result<ExecutionOutcome, AgentError>;

pub(super) fn outcome(result: &Settled) -> Outcome {
    match result {
        Ok(ExecutionOutcome::Cancelled) => Outcome::Cancelled,
        Ok(_) => Outcome::Finished,
        Err(error) => Outcome::Failed(add(Faults::NONE, error, true)),
    }
}

fn add(faults: Faults, error: &AgentError, counts: bool) -> Faults {
    let beside = |faults: Faults, result: &Settled| match result {
        Err(failed) => add(faults, failed, counts),
        Ok(_) if counts => faults.beside_a_result(),
        Ok(_) => faults,
    };
    match error {
        AgentError::ExecutionObservation {
            error,
            execution_result: None,
        } => add(faults, error, counts),
        AgentError::ExecutionObservation {
            error,
            execution_result: Some(result),
        } => beside(add(faults, error, false), result),
        AgentError::StorageAfterExecution {
            execution_result, ..
        } => beside(faults, execution_result),
        AgentError::MultipleOperationFailures {
            first_error,
            subsequent_error,
        } => add(add(faults, first_error, counts), subsequent_error, counts),
        AgentError::OperationAndCleanupFailure {
            operation_error,
            cleanup_error,
        } => add(add(faults, operation_error, counts), cleanup_error, counts),
        AgentError::AfterInvocationHooks {
            execution_result, ..
        } => {
            let faults = match execution_result.as_ref() {
                Err(failed) => add(faults, failed, false),
                Ok(_) => faults,
            };
            faults.and(Fault {
                retryable: false,
                limit: false,
                counts,
            })
        }
        single @ (AgentError::AttachmentUnavailable(_)
        | AgentError::AttachmentAuthorizationStale
        | AgentError::OutputRetentionLimit
        | AgentError::DiagnosticLimit
        | AgentError::Configuration(_)
        | AgentError::SubmissionConflict
        | AgentError::SubmissionUnresolved
        | AgentError::Scheduling(_)
        | AgentError::StorageDuringClose { .. }
        | AgentError::Storage(_)
        | AgentError::StorageInitialization { .. }
        | AgentError::Unsupported(_)
        | AgentError::InvalidInput(_)
        | AgentError::RefusedAfterSave
        | AgentError::AfterSaveUnavailable
        | AgentError::UnknownApp(_)
        | AgentError::ViewChanged
        | AgentError::UserImage(_)
        | AgentError::UserFile(_)
        | AgentError::ImageInputRefused(_)
        | AgentError::MessageTooLarge { .. }
        | AgentError::Busy
        | AgentError::ApprovalModeChanged
        | AgentError::Closed
        | AgentError::SteeringUnconfirmed
        | AgentError::StalePermission
        | AgentError::Protocol(_)
        | AgentError::AgentUnavailable
        | AgentError::AuthenticationRequired { .. }
        | AgentError::UsageLimitReached(_)
        | AgentError::ContextNotRestored { .. }
        | AgentError::Provider { .. }
        | AgentError::Transport(_)
        | AgentError::AgentExited(_)
        | AgentError::Deadline
        | AgentError::StartupDeadline(_)
        | AgentError::Backpressure
        | AgentError::CleanupUncertain
        | AgentError::AuditFailure
        | AgentError::AuditAndCleanupFailure
        | AgentError::PermissionAnswerDeliveryAndAuditFailure { .. }
        | AgentError::BeforeInvocationHook(_)) => faults.and(Fault {
            retryable: single.leaves_work_owed(),
            limit: single.blocks_immediate_resume(),
            counts,
        }),
    }
}

pub(super) fn retryable() -> AgentError {
    AgentError::Transport("lost".into())
}

pub(super) fn refused() -> AgentError {
    AgentError::InvalidInput("refused".into())
}

pub(super) fn limit() -> AgentError {
    AgentError::UsageLimitReached(UsageLimit::timed_reset(
        UsageLimitProvider::of(nessa_types::agents::AgentId::CODEX),
        UsageLimitKind::FiveHour,
        1,
        None,
    ))
}

pub(super) fn limit_beside_a_retryable_failure() -> AgentError {
    AgentError::ExecutionObservation {
        error: Box::new(limit()),
        execution_result: Some(Box::new(Err(retryable()))),
    }
}

pub(super) fn nested(first: &AgentError, second: &AgentError) -> Vec<AgentError> {
    let boxed = |error: &AgentError| Box::new(error.clone());
    let results = [
        Ok(ExecutionOutcome::Completed),
        Ok(ExecutionOutcome::Cancelled),
        Err(second.clone()),
    ];
    let mut errors = vec![
        AgentError::ExecutionObservation {
            error: boxed(first),
            execution_result: None,
        },
        AgentError::MultipleOperationFailures {
            first_error: boxed(first),
            subsequent_error: boxed(second),
        },
        AgentError::OperationAndCleanupFailure {
            operation_error: boxed(first),
            cleanup_error: boxed(second),
        },
    ];
    for result in results {
        errors.push(AgentError::ExecutionObservation {
            error: boxed(first),
            execution_result: Some(Box::new(result.clone())),
        });
        errors.push(AgentError::StorageAfterExecution {
            error: StorageError::Io("disk".into()),
            execution_result: Box::new(result.clone()),
        });
        errors.push(AgentError::AfterInvocationHooks {
            failures: Vec::<HookFailure>::new(),
            execution_result: Box::new(result),
        });
    }
    errors
}

pub(super) fn single() -> Vec<AgentError> {
    let failed = AttachmentPhase::Failed;
    let exit = AgentExit::default();
    let mut errors: Vec<_> = [
        AttachmentPhase::Absent,
        AttachmentPhase::Waiting,
        AttachmentPhase::Starting,
        AttachmentPhase::Attached,
        failed(AttachmentFailureCode::Audit),
        failed(AttachmentFailureCode::Provider),
        failed(AttachmentFailureCode::Storage),
        failed(AttachmentFailureCode::Cleanup),
        failed(AttachmentFailureCode::AgentUnavailable),
        failed(AttachmentFailureCode::ContextNotRestored),
        failed(AttachmentFailureCode::AgentExited(exit)),
    ]
    .map(AgentError::AttachmentUnavailable)
    .into();
    errors.extend(
        [
            StorageError::Closed,
            StorageError::ReadCapacity,
            StorageError::ReadWorkerPanicked,
            StorageError::DiagnosticLimit,
            StorageError::Busy,
            StorageError::Io("disk".into()),
            StorageError::Corrupt("bytes".into()),
            StorageError::Store("schema".into()),
            StorageError::AnotherVersion { found: None },
            StorageError::IdentityMismatch,
            StorageError::ChangesRequired,
            StorageError::Unresolved,
            StorageError::TooLarge,
            StorageError::CommittedReadUnavailable,
        ]
        .map(AgentError::Storage),
    );
    let released = || Box::new(Ok(CloseOutcome { forced: false }));
    let step = AgentStartupStep::new(AgentStartupPhase::Session, AgentStartupContext::New);
    let text = || String::from("why");
    errors.extend([
        AgentError::AttachmentAuthorizationStale,
        AgentError::OutputRetentionLimit,
        AgentError::DiagnosticLimit,
        AgentError::Configuration(text()),
        AgentError::SubmissionConflict,
        AgentError::SubmissionUnresolved,
        AgentError::Scheduling(SchedulingError::InvalidCapacity),
        AgentError::StorageDuringClose {
            error: StorageError::Busy,
            cleanup_result: released(),
        },
        AgentError::StorageInitialization {
            error: StorageError::Busy,
            cleanup_result: released(),
        },
        AgentError::Unsupported(text()),
        refused(),
        AgentError::RefusedAfterSave,
        AgentError::AfterSaveUnavailable,
        AgentError::UnknownApp(UnknownApp::NoMcpToolCall),
        AgentError::UserImage(UserImageError::Missing),
        AgentError::UserFile(UserFileError::NotHeld),
        AgentError::ImageInputRefused(ImageInputRefusal::NotOffered),
        AgentError::MessageTooLarge {
            encoded_bytes: 2,
            max_bytes: 1,
        },
        AgentError::Busy,
        AgentError::ApprovalModeChanged,
        AgentError::Closed,
        AgentError::SteeringUnconfirmed,
        AgentError::StalePermission,
        AgentError::Protocol(text()),
        AgentError::AgentUnavailable,
        AgentError::AuthenticationRequired { diagnostic: None },
        limit(),
        AgentError::ContextNotRestored { diagnostic: None },
        AgentError::Provider {
            code: 1,
            diagnostic: None,
        },
        retryable(),
        AgentError::AgentExited(exit),
        AgentError::Deadline,
        AgentError::StartupDeadline(step),
        AgentError::Backpressure,
        AgentError::CleanupUncertain,
        AgentError::AuditFailure,
        AgentError::AuditAndCleanupFailure,
        AgentError::PermissionAnswerDeliveryAndAuditFailure {
            delivery_error: Box::new(limit()),
            cleanup_error: None,
        },
        AgentError::BeforeInvocationHook(HookFailure {
            index: 0,
            error: HookError::Failed(text()),
        }),
    ]);
    errors
}
