//! Reads an [`AgentError`] as what failed first, what failed after it, and the
//! outcome that is known all the same.
//!
//! ```text
//! AgentError (a tree) ──▶ Failure { first, also, outcome } ──▶ one error type per operation
//! ```
//! This is the only reader of the old error for the handles. Its match has no
//! wildcard, and neither have the operations' own.

use super::causes::{
    store_sentence, Aftermath, EvidenceFault, InputRefusal, Leftover, ProviderFault, StartFault,
    UsageLimit,
};
use crate::agent_execution::{
    agents::{AgentError, AttachmentFailureCode, AttachmentPhase, ProviderDiagnostic},
    hooks::{HookError, HookFailure},
    sessions::StorageError,
};
use nessa_agent_domain::agent_execution::executions::{ExecutionOutcome, SchedulingError};
use std::fmt;

/// One failure, without anything nested in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Fault {
    /// The agent program is not there to take the call.
    NotReady(AttachmentPhase),
    /// The agent is closing or closed.
    Closed,
    /// The queue is full.
    Full,
    /// The id was used for another message.
    IdTaken,
    /// Something else already runs.
    Busy,
    /// Nothing says what became of it.
    Unresolved,
    /// The host's own check, asked after the save, refused it.
    HostRefused,
    /// The host's own check, asked after the save, could not answer.
    HostUnavailable,
    /// The agent program was asked to take it in, and nothing says whether it did.
    Unanswered,
    /// The review is not waiting any more.
    StaleReview,
    Input(InputRefusal),
    Start(StartFault),
    Provider(ProviderFault),
    Audit,
    Store(StorageError),
    OutputLimit,
    /// A hook before the turn refused it.
    HookBefore(HookFailure),
    /// A hook after the turn failed.
    HookAfter(HookFailure),
    /// More was said about a failure than is kept.
    Cut,
    Left(Leftover),
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotReady(_) => f.write_str("the agent program is not ready"),
            Self::Closed => f.write_str("the agent is closed"),
            Self::Full => f.write_str("too many messages wait already"),
            Self::IdTaken => f.write_str("the id was used for another message"),
            Self::Busy => f.write_str("the agent is busy"),
            Self::Unresolved => f.write_str("nothing says what became of it"),
            Self::HostRefused => f.write_str("the host's own check refused it"),
            Self::HostUnavailable => f.write_str("the host's own check could not answer"),
            Self::Unanswered => f.write_str("nothing says whether the agent took it in"),
            Self::StaleReview => f.write_str("the review is not waiting any more"),
            Self::Input(why) => why.fmt(f),
            Self::Start(why) => why.fmt(f),
            Self::Provider(why) => why.fmt(f),
            Self::Audit => EvidenceFault::Audit.fmt(f),
            Self::Store(why) => f.write_str(&store_sentence(why)),
            Self::OutputLimit => f.write_str("the turn said more than is kept"),
            Self::HookBefore(failure) => {
                f.write_str("a hook refused the turn")?;
                hook_words(f, failure)
            }
            Self::HookAfter(failure) => {
                f.write_str("a hook failed after the turn")?;
                hook_words(f, failure)
            }
            Self::Cut => f.write_str("more was said about a failure than is kept"),
            Self::Left(what) => what.fmt(f),
        }
    }
}

fn hook_words(f: &mut fmt::Formatter<'_>, failure: &HookFailure) -> fmt::Result {
    match &failure.error {
        HookError::Failed(why) => write!(f, ": {why}"),
        HookError::Panicked => f.write_str(": it panicked"),
    }
}

/// What an [`AgentError`] says, in order.
pub(super) struct Failure {
    /// The failure that came first.
    pub first: Fault,
    /// The others.
    pub also: Aftermath,
    /// The outcome the turn reached, when a failure came after it.
    pub outcome: Option<ExecutionOutcome>,
}

impl Failure {
    pub(super) fn new(error: &AgentError) -> Self {
        let mut read = Read::default();
        read.error(error);
        let mut faults = read.faults.into_iter();
        let first = faults.next().unwrap_or(Fault::Unresolved);
        let mut also = Aftermath::default();
        let mut told = vec![first.clone()];
        for fault in faults {
            if !told.contains(&fault) {
                also.add(&fault);
                told.push(fault);
            }
        }
        Self {
            first,
            also,
            outcome: read.outcome,
        }
    }

    /// All of it as one list.
    pub(super) fn told(self) -> Aftermath {
        self.also.after(&self.first)
    }
}

#[derive(Default)]
struct Read {
    faults: Vec<Fault>,
    outcome: Option<ExecutionOutcome>,
}

impl Read {
    fn result(&mut self, result: &Result<ExecutionOutcome, AgentError>) {
        match result {
            Ok(outcome) => self.outcome = Some(*outcome),
            Err(error) => self.error(error),
        }
    }

    fn cleanup<T>(&mut self, result: &Result<T, AgentError>) {
        if let Err(error) = result {
            self.error(error);
        }
    }

    fn error(&mut self, error: &AgentError) {
        let single = match error {
            AgentError::ExecutionObservation {
                error,
                execution_result,
            } => {
                if let Some(result) = execution_result {
                    self.result(result);
                }
                return self.error(error);
            }
            AgentError::MultipleOperationFailures {
                first_error,
                subsequent_error,
            } => {
                self.error(first_error);
                return self.error(subsequent_error);
            }
            AgentError::OperationAndCleanupFailure {
                operation_error,
                cleanup_error,
            } => {
                self.error(operation_error);
                return self.error(cleanup_error);
            }
            AgentError::StorageDuringClose {
                error,
                cleanup_result,
            }
            | AgentError::StorageInitialization {
                error,
                cleanup_result,
            } => {
                self.faults.push(Fault::Store(error.clone()));
                return self.cleanup(cleanup_result);
            }
            AgentError::StorageAfterExecution {
                error,
                execution_result,
            } => {
                self.result(execution_result);
                Fault::Store(error.clone())
            }
            AgentError::AuditAndCleanupFailure => {
                self.faults.push(Fault::Audit);
                Fault::Left(Leftover::Program)
            }
            AgentError::PermissionAnswerDeliveryAndAuditFailure {
                delivery_error,
                cleanup_error,
            } => {
                self.error(delivery_error);
                self.faults.push(Fault::Audit);
                if let Some(error) = cleanup_error {
                    self.error(error);
                }
                return;
            }
            AgentError::AfterInvocationHooks {
                failures,
                execution_result,
            } => {
                self.result(execution_result);
                self.faults
                    .extend(failures.iter().cloned().map(Fault::HookAfter));
                return;
            }
            AgentError::AttachmentUnavailable(phase) => Fault::NotReady(*phase),
            AgentError::AttachmentAuthorizationStale => Fault::Start(StartFault::Closed),
            AgentError::OutputRetentionLimit => Fault::OutputLimit,
            AgentError::DiagnosticLimit => Fault::Cut,
            AgentError::Configuration(why) => Fault::Start(StartFault::Settings(why.clone())),
            AgentError::SubmissionConflict | AgentError::Scheduling(SchedulingError::Duplicate) => {
                Fault::IdTaken
            }
            AgentError::Scheduling(SchedulingError::Full) => Fault::Full,
            AgentError::Scheduling(SchedulingError::InvalidCapacity) => Fault::Start(
                StartFault::Settings(SchedulingError::InvalidCapacity.to_string()),
            ),
            AgentError::SubmissionUnresolved => Fault::Unresolved,
            AgentError::SteeringUnconfirmed => Fault::Unanswered,
            AgentError::Storage(error) => Fault::Store(error.clone()),
            AgentError::Unsupported(what) => Fault::Start(StartFault::Unsupported(what.clone())),
            AgentError::InvalidInput(why) => Fault::Input(InputRefusal::Invalid(why.clone())),
            AgentError::RefusedAfterSave => Fault::HostRefused,
            AgentError::AfterSaveUnavailable => Fault::HostUnavailable,
            AgentError::UnknownApp(why) => Fault::Input(InputRefusal::UnknownApp(*why)),
            AgentError::ViewChanged => Fault::Input(InputRefusal::ViewChanged),
            AgentError::UserImage(why) => Fault::Input(InputRefusal::ImageBytes(*why)),
            AgentError::UserFile(why) => Fault::Input(InputRefusal::File(*why)),
            AgentError::ImageInputRefused(why) => Fault::Input(InputRefusal::Image(*why)),
            AgentError::MessageTooLarge {
                encoded_bytes,
                max_bytes,
            } => Fault::Input(InputRefusal::TooLarge {
                bytes: *encoded_bytes,
                limit: *max_bytes,
            }),
            AgentError::Busy => Fault::Busy,
            AgentError::ApprovalModeChanged => Fault::Input(InputRefusal::AccessChanged),
            AgentError::Closed => Fault::Closed,
            AgentError::StalePermission => Fault::StaleReview,
            AgentError::Protocol(why) => Fault::Provider(ProviderFault::BrokeProtocol(why.clone())),
            AgentError::AgentUnavailable => Fault::Start(StartFault::NotOffered),
            AgentError::AuthenticationRequired { diagnostic } => {
                Fault::Provider(ProviderFault::SignIn {
                    said: words(diagnostic),
                })
            }
            AgentError::UsageLimitReached(limit) => {
                Fault::Provider(ProviderFault::UsageLimit(UsageLimit::new(limit.clone())))
            }
            AgentError::ContextNotRestored { diagnostic } => {
                Fault::Start(StartFault::ContextNotRestored {
                    said: words(diagnostic),
                })
            }
            AgentError::Provider { code, diagnostic } => Fault::Provider(ProviderFault::Refused {
                code: *code,
                said: words(diagnostic),
            }),
            AgentError::Transport(why) => Fault::Provider(ProviderFault::Lost(why.clone())),
            AgentError::AgentExited(exit) => Fault::Provider(ProviderFault::Exited(*exit)),
            AgentError::Deadline => Fault::Provider(ProviderFault::Silent),
            AgentError::StartupDeadline(step) => Fault::Start(StartFault::TookTooLong(*step)),
            AgentError::Backpressure => Fault::Provider(ProviderFault::Overran),
            AgentError::CleanupUncertain => Fault::Left(Leftover::Program),
            AgentError::AuditFailure => Fault::Audit,
            AgentError::BeforeInvocationHook(failure) => Fault::HookBefore(failure.clone()),
        };
        self.faults.push(single);
    }
}

fn words(diagnostic: &Option<ProviderDiagnostic>) -> Option<String> {
    diagnostic
        .as_ref()
        .map(|diagnostic| diagnostic.as_str().to_owned())
}

/// Why the program is not there, for a call that needs it.
pub(super) fn phase_fault(phase: AttachmentPhase) -> StartFault {
    match phase {
        AttachmentPhase::Failed(code) => match code {
            AttachmentFailureCode::Audit => StartFault::Unrecorded(EvidenceFault::Audit),
            AttachmentFailureCode::Storage => StartFault::Unrecorded(EvidenceFault::Store),
            AttachmentFailureCode::Provider | AttachmentFailureCode::Cleanup => {
                StartFault::Interrupted
            }
            AttachmentFailureCode::AgentUnavailable => StartFault::NotOffered,
            AttachmentFailureCode::ContextNotRestored => {
                StartFault::ContextNotRestored { said: None }
            }
            AttachmentFailureCode::AgentExited(exit) => {
                StartFault::Provider(ProviderFault::Exited(exit))
            }
        },
        AttachmentPhase::Absent
        | AttachmentPhase::Waiting
        | AttachmentPhase::Starting
        | AttachmentPhase::Attached => StartFault::Interrupted,
    }
}

/// A failure of the start, or of the agent while it had no turn.
impl From<&AgentError> for StartFault {
    fn from(error: &AgentError) -> Self {
        start_fault(Failure::new(error).first)
    }
}

pub(super) fn start_fault(first: Fault) -> StartFault {
    match first {
        Fault::Start(why) => why,
        Fault::NotReady(phase) => phase_fault(phase),
        Fault::Closed => StartFault::Closed,
        Fault::Input(why) => StartFault::Input(why),
        Fault::Provider(why) => StartFault::Provider(why),
        Fault::Audit => StartFault::Unrecorded(EvidenceFault::Audit),
        Fault::Store(why) => StartFault::Store(why),
        Fault::Full
        | Fault::IdTaken
        | Fault::Busy
        | Fault::Unresolved
        | Fault::HostRefused
        | Fault::HostUnavailable
        | Fault::Unanswered
        | Fault::StaleReview
        | Fault::OutputLimit
        | Fault::HookBefore(_)
        | Fault::HookAfter(_)
        | Fault::Cut
        | Fault::Left(_) => StartFault::Interrupted,
    }
}
