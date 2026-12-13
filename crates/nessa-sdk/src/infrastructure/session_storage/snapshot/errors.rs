use crate::application::agent_execution::agents::{
    AccountPlan, AgentError, AgentExit, AgentStartupContext, AgentStartupPhase, AgentStartupStep,
    AttachmentFailureCode, AttachmentPhase, ProviderDiagnostic, UsageLimit, UsageLimitKind,
    UsageLimitProvider, UsageLimitRecovery,
};
use crate::application::agent_execution::hooks::{HookError, HookFailure};
use crate::application::agent_execution::providers::{
    CloseOutcome, ImageInputRefusal, UserFileError, UserImageError,
};
use crate::application::agent_execution::sessions::{
    StorageError, StorageShutdownFailure, UnknownApp,
};
use crate::domain::agent_execution::executions::{ExecutionOutcome, SchedulingError};
use crate::domain::common::value_objects::ImageMediaType;
use serde::{de, Deserialize, Deserializer, Serialize, Serializer};

pub(super) struct SavedProviderDiagnostic(ProviderDiagnostic);
impl Serialize for SavedProviderDiagnostic {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.0.as_str())
    }
}
impl<'de> Deserialize<'de> for SavedProviderDiagnostic {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        ProviderDiagnostic::restore(String::deserialize(deserializer)?)
            .map(Self)
            .map_err(de::Error::custom)
    }
}
/// A usage limit's agent, saved as its display name.
pub(super) struct SavedUsageLimitProvider(UsageLimitProvider);
impl Serialize for SavedUsageLimitProvider {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match nessa_types::agents::vendors::compiled(self.0.agent()) {
            Some(descriptor) => serializer.serialize_str(descriptor.display_name),
            None => serializer.serialize_str(self.0.agent().name()),
        }
    }
}
impl<'de> Deserialize<'de> for SavedUsageLimitProvider {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let saved = String::deserialize(deserializer)?;
        nessa_types::agents::vendors::ids()
            .find(|agent| {
                nessa_types::agents::vendors::compiled(*agent)
                    .is_some_and(|descriptor| descriptor.display_name == saved)
            })
            .or_else(|| nessa_types::agents::AgentId::parse(&saved))
            .map(|agent| Self(UsageLimitProvider::of(agent)))
            .ok_or_else(|| de::Error::custom(format_args!("unknown usage limit agent `{saved}`")))
    }
}
impl From<SavedUsageLimitProvider> for UsageLimitProvider {
    fn from(value: SavedUsageLimitProvider) -> Self {
        value.0
    }
}
impl From<UsageLimitProvider> for SavedUsageLimitProvider {
    fn from(value: UsageLimitProvider) -> Self {
        Self(value)
    }
}
/// The account's plan saved with a usage limit.
#[derive(Serialize, Deserialize)]
pub(super) struct SavedAccountPlan {
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    upgrade_url: Option<String>,
}
impl SavedAccountPlan {
    fn restore(self) -> Result<AccountPlan, StorageError> {
        AccountPlan::new(&self.name, self.upgrade_url.as_deref())
            .ok_or_else(|| StorageError::Corrupt("a saved plan has no name".into()))
    }
}
impl From<&AccountPlan> for SavedAccountPlan {
    fn from(plan: &AccountPlan) -> Self {
        Self {
            name: plan.name().to_owned(),
            upgrade_url: plan.upgrade_url().map(str::to_owned),
        }
    }
}

#[derive(Serialize, Deserialize)]
pub(super) enum SavedUsageLimitKind {
    FiveHour,
    SevenDay,
    ModelSpecific,
    Overage,
    Unspecified,
}
impl From<SavedUsageLimitKind> for UsageLimitKind {
    fn from(value: SavedUsageLimitKind) -> Self {
        match value {
            SavedUsageLimitKind::FiveHour => Self::FiveHour,
            SavedUsageLimitKind::SevenDay => Self::SevenDay,
            SavedUsageLimitKind::ModelSpecific => Self::ModelSpecific,
            SavedUsageLimitKind::Overage => Self::Overage,
            SavedUsageLimitKind::Unspecified => Self::Unspecified,
        }
    }
}
impl From<UsageLimitKind> for SavedUsageLimitKind {
    fn from(value: UsageLimitKind) -> Self {
        match value {
            UsageLimitKind::FiveHour => Self::FiveHour,
            UsageLimitKind::SevenDay => Self::SevenDay,
            UsageLimitKind::ModelSpecific => Self::ModelSpecific,
            UsageLimitKind::Overage => Self::Overage,
            UsageLimitKind::Unspecified => Self::Unspecified,
        }
    }
}
#[derive(Serialize, Deserialize)]
pub(super) enum SavedUsageLimitRecovery {
    TimedReset,
    UserAction,
    Unknown,
}
impl From<SavedUsageLimitRecovery> for UsageLimitRecovery {
    fn from(value: SavedUsageLimitRecovery) -> Self {
        match value {
            SavedUsageLimitRecovery::TimedReset => Self::TimedReset,
            SavedUsageLimitRecovery::UserAction => Self::UserAction,
            SavedUsageLimitRecovery::Unknown => Self::Unknown,
        }
    }
}
impl From<UsageLimitRecovery> for SavedUsageLimitRecovery {
    fn from(value: UsageLimitRecovery) -> Self {
        match value {
            UsageLimitRecovery::TimedReset => Self::TimedReset,
            UsageLimitRecovery::UserAction => Self::UserAction,
            UsageLimitRecovery::Unknown => Self::Unknown,
        }
    }
}
/// An image encoding as saved: a closed set, so an unknown one is a corrupt
/// record at decoding rather than a string to interpret afterwards.
#[derive(Serialize, Deserialize)]
pub(super) enum MediaType {
    Png,
    Jpeg,
    Gif,
    Webp,
}
impl From<MediaType> for ImageMediaType {
    fn from(value: MediaType) -> Self {
        match value {
            MediaType::Png => Self::Png,
            MediaType::Jpeg => Self::Jpeg,
            MediaType::Gif => Self::Gif,
            MediaType::Webp => Self::Webp,
        }
    }
}
impl From<ImageMediaType> for MediaType {
    fn from(value: ImageMediaType) -> Self {
        match value {
            ImageMediaType::Png => Self::Png,
            ImageMediaType::Jpeg => Self::Jpeg,
            ImageMediaType::Gif => Self::Gif,
            ImageMediaType::Webp => Self::Webp,
        }
    }
}
#[derive(Serialize, Deserialize)]
pub(super) enum Outcome {
    Completed,
    OutputLimit,
    RequestLimit,
    Refused,
    Cancelled,
}
impl From<Outcome> for ExecutionOutcome {
    fn from(value: Outcome) -> Self {
        match value {
            Outcome::Completed => Self::Completed,
            Outcome::OutputLimit => Self::OutputLimit,
            Outcome::RequestLimit => Self::RequestLimit,
            Outcome::Refused => Self::Refused,
            Outcome::Cancelled => Self::Cancelled,
        }
    }
}
impl From<ExecutionOutcome> for Outcome {
    fn from(value: ExecutionOutcome) -> Self {
        match value {
            ExecutionOutcome::Completed => Self::Completed,
            ExecutionOutcome::OutputLimit => Self::OutputLimit,
            ExecutionOutcome::RequestLimit => Self::RequestLimit,
            ExecutionOutcome::Refused => Self::Refused,
            ExecutionOutcome::Cancelled => Self::Cancelled,
        }
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) enum StorageFailure {
    Closed,
    ReadCapacity,
    ReadWorkerPanicked,
    ShutdownFailures(Box<ShutdownDiagnostics>),
    Busy,
    Io(String),
    Corrupt(String),
    IdentityMismatch,
    ChangesRequired,
    Unresolved,
    TooLarge,
    CommittedReadUnavailable,
    DiagnosticLimit,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ShutdownDiagnostics {
    read: StorageFailure,
    runtime: StorageFailure,
}
impl TryFrom<StorageFailure> for StorageError {
    type Error = StorageError;

    fn try_from(value: StorageFailure) -> Result<Self, Self::Error> {
        Ok(match value {
            StorageFailure::Busy => Self::Busy,
            StorageFailure::Closed => Self::Closed,
            StorageFailure::ReadCapacity => Self::ReadCapacity,
            StorageFailure::ReadWorkerPanicked => Self::ReadWorkerPanicked,
            StorageFailure::ShutdownFailures(failure) => Self::ShutdownFailures(Box::new(
                StorageShutdownFailure::new(failure.read.try_into()?, failure.runtime.try_into()?)?,
            )),
            StorageFailure::IdentityMismatch => Self::IdentityMismatch,
            StorageFailure::Io(value) => Self::Io(value),
            StorageFailure::Corrupt(value) => Self::Corrupt(value),
            StorageFailure::ChangesRequired => Self::ChangesRequired,
            StorageFailure::Unresolved => Self::Unresolved,
            StorageFailure::TooLarge => Self::TooLarge,
            StorageFailure::CommittedReadUnavailable => Self::CommittedReadUnavailable,
            StorageFailure::DiagnosticLimit => Self::DiagnosticLimit,
        })
    }
}
impl From<StorageError> for StorageFailure {
    fn from(value: StorageError) -> Self {
        match value {
            StorageError::Busy => Self::Busy,
            StorageError::Closed => Self::Closed,
            StorageError::ReadCapacity => Self::ReadCapacity,
            StorageError::ReadWorkerPanicked => Self::ReadWorkerPanicked,
            StorageError::ShutdownFailures(failure) => {
                let (read, runtime) = failure.into_parts();
                Self::ShutdownFailures(Box::new(ShutdownDiagnostics {
                    read: read.into(),
                    runtime: runtime.into(),
                }))
            }
            StorageError::IdentityMismatch => Self::IdentityMismatch,
            StorageError::Io(value) => Self::Io(value),
            StorageError::Corrupt(value) => Self::Corrupt(value),
            // A failed save never records another version. Keeping that variant
            // out of the saved failure leaves the acknowledgement shape unchanged.
            StorageError::AnotherVersion { .. } => Self::Corrupt("record version".into()),
            // A store failure is retryable. Saving it as I/O keeps that, and
            // leaves the acknowledgement shape unchanged.
            StorageError::Store(value) => Self::Io(value),
            StorageError::ChangesRequired => Self::ChangesRequired,
            StorageError::Unresolved => Self::Unresolved,
            StorageError::TooLarge => Self::TooLarge,
            StorageError::CommittedReadUnavailable => Self::CommittedReadUnavailable,
            StorageError::DiagnosticLimit => Self::DiagnosticLimit,
        }
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Hook {
    index: usize,
    error: HookProblem,
}
#[derive(Serialize, Deserialize)]
enum HookProblem {
    Failed(String),
    Panicked,
}
impl From<HookFailure> for Hook {
    fn from(value: HookFailure) -> Self {
        Self {
            index: value.index,
            error: match value.error {
                HookError::Failed(text) => HookProblem::Failed(text),
                HookError::Panicked => HookProblem::Panicked,
            },
        }
    }
}
impl From<Hook> for HookFailure {
    fn from(value: Hook) -> Self {
        Self {
            index: value.index,
            error: match value.error {
                HookProblem::Failed(text) => HookError::Failed(text),
                HookProblem::Panicked => HookError::Panicked,
            },
        }
    }
}
/// A saved usage limit.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SavedUsageLimit {
    provider: SavedUsageLimitProvider,
    kind: SavedUsageLimitKind,
    recovery: SavedUsageLimitRecovery,
    resets_at_ms: Option<u64>,
    diagnostic: Option<SavedProviderDiagnostic>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    plan: Option<SavedAccountPlan>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) enum SavedError {
    AttachmentUnavailable(AttachmentState),
    AttachmentAuthorizationStale,
    OutputRetentionLimit,
    DiagnosticLimit,
    Configuration(String),
    SubmissionConflict,
    SubmissionUnresolved,
    ExecutionObservation {
        error: Box<SavedError>,
        execution_result: Option<Box<Result<Outcome, SavedError>>>,
    },
    MultipleOperationFailures {
        first_error: Box<SavedError>,
        subsequent_error: Box<SavedError>,
    },
    OperationAndCleanupFailure {
        operation_error: Box<SavedError>,
        cleanup_error: Box<SavedError>,
    },
    Scheduling(ScheduleError),
    StorageDuringClose {
        error: StorageFailure,
        cleanup_result: Box<Result<Cleanup, SavedError>>,
    },
    Unsupported(String),
    InvalidInput(String),
    UnknownAppNoMcpToolCall,
    UnknownAppDifferentMcpTool,
    UserFileNotOffered,
    UserFileNotHeld,
    UserFileUnavailable,
    UserFileMismatch,
    UserFileOccupied,
    UserFileCancelled,
    UserFileAudit,
    UserFileUncertain,
    UserImageMissing,
    UserImageUnavailable,
    UserImageMismatch,
    ImageInputNotOffered,
    ImageInputAgentDoesNotAccept,
    ImageInputMediaType(MediaType),
    ImageInputImageTooLarge {
        size: u64,
        max_bytes: u64,
    },
    MessageTooLarge {
        encoded_bytes: u64,
        max_bytes: u64,
    },
    Protocol(String),
    Transport(String),
    AgentExited(SavedAgentExit),
    Busy,
    ApprovalModeChanged,
    Closed,
    SteeringUnconfirmed,
    RefusedAfterSave,
    AfterSaveUnavailable,
    StalePermission,
    Deadline,
    StartupDeadline(StartupStep),
    Backpressure,
    CleanupUncertain,
    AuditFailure,
    AuditAndCleanupFailure,
    PermissionAnswerDeliveryAndAuditFailure {
        delivery_error: Box<SavedError>,
        cleanup_error: Option<Box<SavedError>>,
    },
    AgentUnavailable,
    AuthenticationRequired {
        diagnostic: Option<SavedProviderDiagnostic>,
    },
    ContextNotRestored {
        diagnostic: Option<SavedProviderDiagnostic>,
    },
    /// Boxed: the same JSON as a struct variant, without growing every error.
    UsageLimitReached(Box<SavedUsageLimit>),
    Provider {
        code: i64,
        diagnostic: Option<SavedProviderDiagnostic>,
    },
    BeforeInvocationHook(Hook),
    AfterInvocationHooks {
        failures: Vec<Hook>,
        execution_result: Box<Result<Outcome, SavedError>>,
    },
    Storage(StorageFailure),
    StorageInitialization {
        error: StorageFailure,
        cleanup_result: Box<Result<Cleanup, SavedError>>,
    },
    StorageAfterExecution {
        error: StorageFailure,
        execution_result: Box<Result<Outcome, SavedError>>,
    },
}
#[derive(Serialize, Deserialize)]
pub(super) enum AttachmentState {
    Absent,
    Waiting,
    Starting,
    Attached,
    Failed(AttachmentFailure),
}
#[derive(Serialize, Deserialize)]
pub(super) enum AttachmentFailure {
    Audit,
    Provider,
    Storage,
    Cleanup,
    AgentUnavailable,
    ContextNotRestored,
    AgentExited(SavedAgentExit),
}
/// Saved counterpart of [`AgentExit`].
#[derive(Serialize, Deserialize)]
pub(super) struct SavedAgentExit {
    code: Option<i32>,
    signal: Option<i32>,
}
impl From<AgentExit> for SavedAgentExit {
    fn from(value: AgentExit) -> Self {
        Self {
            code: value.code,
            signal: value.signal,
        }
    }
}
impl From<SavedAgentExit> for AgentExit {
    fn from(value: SavedAgentExit) -> Self {
        Self {
            code: value.code,
            signal: value.signal,
        }
    }
}
impl From<AttachmentPhase> for AttachmentState {
    fn from(value: AttachmentPhase) -> Self {
        match value {
            AttachmentPhase::Absent => Self::Absent,
            AttachmentPhase::Waiting => Self::Waiting,
            AttachmentPhase::Starting => Self::Starting,
            AttachmentPhase::Attached => Self::Attached,
            AttachmentPhase::Failed(code) => Self::Failed(match code {
                AttachmentFailureCode::Audit => AttachmentFailure::Audit,
                AttachmentFailureCode::Provider => AttachmentFailure::Provider,
                AttachmentFailureCode::Storage => AttachmentFailure::Storage,
                AttachmentFailureCode::Cleanup => AttachmentFailure::Cleanup,
                AttachmentFailureCode::AgentUnavailable => AttachmentFailure::AgentUnavailable,
                AttachmentFailureCode::ContextNotRestored => AttachmentFailure::ContextNotRestored,
                AttachmentFailureCode::AgentExited(exit) => {
                    AttachmentFailure::AgentExited(exit.into())
                }
            }),
        }
    }
}
impl From<AttachmentState> for AttachmentPhase {
    fn from(value: AttachmentState) -> Self {
        match value {
            AttachmentState::Absent => Self::Absent,
            AttachmentState::Waiting => Self::Waiting,
            AttachmentState::Starting => Self::Starting,
            AttachmentState::Attached => Self::Attached,
            AttachmentState::Failed(code) => Self::Failed(match code {
                AttachmentFailure::Audit => AttachmentFailureCode::Audit,
                AttachmentFailure::Provider => AttachmentFailureCode::Provider,
                AttachmentFailure::Storage => AttachmentFailureCode::Storage,
                AttachmentFailure::Cleanup => AttachmentFailureCode::Cleanup,
                AttachmentFailure::AgentUnavailable => AttachmentFailureCode::AgentUnavailable,
                AttachmentFailure::ContextNotRestored => AttachmentFailureCode::ContextNotRestored,
                AttachmentFailure::AgentExited(exit) => {
                    AttachmentFailureCode::AgentExited(exit.into())
                }
            }),
        }
    }
}
/// Saved counterpart of the step named by a startup deadline. The context is
/// stored beside the step rather than folded into it, because a restoration can
/// expire during any step.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StartupStep {
    phase: StartupPhase,
    context: StartupContext,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) enum StartupPhase {
    Initialize,
    Session,
    Configure,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) enum StartupContext {
    New,
    Restored,
}
impl From<AgentStartupStep> for StartupStep {
    fn from(value: AgentStartupStep) -> Self {
        Self {
            phase: match value.phase() {
                AgentStartupPhase::Initialize => StartupPhase::Initialize,
                AgentStartupPhase::Session => StartupPhase::Session,
                AgentStartupPhase::Configure => StartupPhase::Configure,
            },
            context: match value.context() {
                AgentStartupContext::New => StartupContext::New,
                AgentStartupContext::Restored => StartupContext::Restored,
            },
        }
    }
}
impl From<StartupStep> for AgentStartupStep {
    fn from(value: StartupStep) -> Self {
        Self::new(
            match value.phase {
                StartupPhase::Initialize => AgentStartupPhase::Initialize,
                StartupPhase::Session => AgentStartupPhase::Session,
                StartupPhase::Configure => AgentStartupPhase::Configure,
            },
            match value.context {
                StartupContext::New => AgentStartupContext::New,
                StartupContext::Restored => AgentStartupContext::Restored,
            },
        )
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Cleanup {
    forced: bool,
}
impl From<CloseOutcome> for Cleanup {
    fn from(value: CloseOutcome) -> Self {
        Self {
            forced: value.forced,
        }
    }
}
impl From<Cleanup> for CloseOutcome {
    fn from(value: Cleanup) -> Self {
        Self {
            forced: value.forced,
        }
    }
}
pub(super) fn decode_result<T, U: From<T>>(
    value: Result<T, SavedError>,
) -> Result<Result<U, AgentError>, StorageError> {
    Ok(match value {
        Ok(value) => Ok(value.into()),
        Err(error) => Err(error.try_into()?),
    })
}
impl TryFrom<SavedError> for AgentError {
    type Error = StorageError;

    fn try_from(value: SavedError) -> Result<Self, Self::Error> {
        Ok(match value {
            SavedError::AttachmentUnavailable(phase) => Self::AttachmentUnavailable(phase.into()),
            SavedError::AttachmentAuthorizationStale => Self::AttachmentAuthorizationStale,
            SavedError::DiagnosticLimit => Self::DiagnosticLimit,
            SavedError::OutputRetentionLimit => Self::OutputRetentionLimit,
            SavedError::SubmissionConflict => Self::SubmissionConflict,
            SavedError::SubmissionUnresolved => Self::SubmissionUnresolved,
            SavedError::Configuration(value) => Self::Configuration(value),
            SavedError::ExecutionObservation {
                error,
                execution_result,
            } => Self::ExecutionObservation {
                error: Box::new((*error).try_into()?),
                execution_result: execution_result
                    .map(|value| decode_result(*value).map(Box::new))
                    .transpose()?,
            },
            SavedError::MultipleOperationFailures {
                first_error,
                subsequent_error,
            } => Self::MultipleOperationFailures {
                first_error: Box::new((*first_error).try_into()?),
                subsequent_error: Box::new((*subsequent_error).try_into()?),
            },
            SavedError::OperationAndCleanupFailure {
                operation_error,
                cleanup_error,
            } => Self::OperationAndCleanupFailure {
                operation_error: Box::new((*operation_error).try_into()?),
                cleanup_error: Box::new((*cleanup_error).try_into()?),
            },
            SavedError::Scheduling(value) => Self::Scheduling(value.into()),
            SavedError::StorageDuringClose {
                error,
                cleanup_result,
            } => Self::StorageDuringClose {
                error: error.try_into()?,
                cleanup_result: Box::new(decode_result(*cleanup_result)?),
            },
            SavedError::Unsupported(value) => Self::Unsupported(value),
            SavedError::UserFileNotOffered => Self::UserFile(UserFileError::NotOffered),
            SavedError::UserFileNotHeld => Self::UserFile(UserFileError::NotHeld),
            SavedError::UserFileUnavailable => Self::UserFile(UserFileError::Unavailable),
            SavedError::UserFileMismatch => Self::UserFile(UserFileError::Mismatch),
            SavedError::UserFileOccupied => Self::UserFile(UserFileError::Occupied),
            SavedError::UserFileCancelled => Self::UserFile(UserFileError::Cancelled),
            SavedError::UserFileAudit => Self::UserFile(UserFileError::Audit),
            SavedError::UserFileUncertain => Self::UserFile(UserFileError::Uncertain),
            SavedError::UserImageMissing => Self::UserImage(UserImageError::Missing),
            SavedError::UserImageUnavailable => Self::UserImage(UserImageError::Unavailable),
            SavedError::UserImageMismatch => Self::UserImage(UserImageError::Mismatch),
            SavedError::ImageInputNotOffered => {
                Self::ImageInputRefused(ImageInputRefusal::NotOffered)
            }
            SavedError::ImageInputAgentDoesNotAccept => {
                Self::ImageInputRefused(ImageInputRefusal::AgentDoesNotAccept)
            }
            SavedError::ImageInputMediaType(media_type) => {
                Self::ImageInputRefused(ImageInputRefusal::MediaType(media_type.into()))
            }
            SavedError::ImageInputImageTooLarge { size, max_bytes } => {
                Self::ImageInputRefused(ImageInputRefusal::ImageTooLarge { size, max_bytes })
            }
            SavedError::MessageTooLarge {
                encoded_bytes,
                max_bytes,
            } => Self::MessageTooLarge {
                encoded_bytes,
                max_bytes,
            },
            SavedError::InvalidInput(value) => Self::InvalidInput(value),
            SavedError::UnknownAppNoMcpToolCall => Self::UnknownApp(UnknownApp::NoMcpToolCall),
            SavedError::UnknownAppDifferentMcpTool => {
                Self::UnknownApp(UnknownApp::DifferentMcpTool)
            }
            SavedError::Protocol(value) => Self::Protocol(value),
            SavedError::Transport(value) => Self::Transport(value),
            SavedError::AgentExited(exit) => Self::AgentExited(exit.into()),
            SavedError::Busy => Self::Busy,
            SavedError::ApprovalModeChanged => Self::ApprovalModeChanged,
            SavedError::Closed => Self::Closed,
            SavedError::AgentUnavailable => Self::AgentUnavailable,
            SavedError::SteeringUnconfirmed => Self::SteeringUnconfirmed,
            SavedError::RefusedAfterSave => Self::RefusedAfterSave,
            SavedError::AfterSaveUnavailable => Self::AfterSaveUnavailable,
            SavedError::StalePermission => Self::StalePermission,
            SavedError::Deadline => Self::Deadline,
            SavedError::StartupDeadline(step) => Self::StartupDeadline(step.into()),
            SavedError::Backpressure => Self::Backpressure,
            SavedError::CleanupUncertain => Self::CleanupUncertain,
            SavedError::AuditFailure => Self::AuditFailure,
            SavedError::AuditAndCleanupFailure => Self::AuditAndCleanupFailure,
            SavedError::PermissionAnswerDeliveryAndAuditFailure {
                delivery_error,
                cleanup_error,
            } => Self::PermissionAnswerDeliveryAndAuditFailure {
                delivery_error: Box::new((*delivery_error).try_into()?),
                cleanup_error: cleanup_error
                    .map(|error| AgentError::try_from(*error).map(Box::new))
                    .transpose()?,
            },
            SavedError::AuthenticationRequired { diagnostic } => Self::AuthenticationRequired {
                diagnostic: diagnostic.map(|value| value.0),
            },
            SavedError::ContextNotRestored { diagnostic } => Self::ContextNotRestored {
                diagnostic: diagnostic.map(|value| value.0),
            },
            SavedError::UsageLimitReached(saved) => {
                let SavedUsageLimit {
                    provider,
                    kind,
                    recovery,
                    resets_at_ms,
                    diagnostic,
                    plan,
                } = *saved;
                Self::UsageLimitReached(
                    UsageLimit::restore(
                        provider.into(),
                        kind.into(),
                        recovery.into(),
                        resets_at_ms,
                        diagnostic.map(|value| value.0),
                    )
                    .map_err(|reason| StorageError::Corrupt(reason.into()))?
                    .with_plan(plan.map(SavedAccountPlan::restore).transpose()?),
                )
            }
            SavedError::Provider { code, diagnostic } => Self::Provider {
                code,
                diagnostic: diagnostic.map(|value| value.0),
            },
            SavedError::BeforeInvocationHook(value) => Self::BeforeInvocationHook(value.into()),
            SavedError::AfterInvocationHooks {
                failures,
                execution_result,
            } => Self::AfterInvocationHooks {
                failures: failures.into_iter().map(Into::into).collect(),
                execution_result: Box::new(decode_result(*execution_result)?),
            },
            SavedError::Storage(value) => Self::Storage(value.try_into()?),
            SavedError::StorageInitialization {
                error,
                cleanup_result,
            } => Self::StorageInitialization {
                error: error.try_into()?,
                cleanup_result: Box::new(decode_result(*cleanup_result)?),
            },
            SavedError::StorageAfterExecution {
                error,
                execution_result,
            } => Self::StorageAfterExecution {
                error: error.try_into()?,
                execution_result: Box::new(decode_result(*execution_result)?),
            },
        })
    }
}
impl From<AgentError> for SavedError {
    fn from(value: AgentError) -> Self {
        match value {
            AgentError::AttachmentUnavailable(phase) => Self::AttachmentUnavailable(phase.into()),
            AgentError::AttachmentAuthorizationStale => Self::AttachmentAuthorizationStale,
            AgentError::DiagnosticLimit => Self::DiagnosticLimit,
            AgentError::OutputRetentionLimit => Self::OutputRetentionLimit,
            AgentError::SubmissionConflict => Self::SubmissionConflict,
            AgentError::SubmissionUnresolved => Self::SubmissionUnresolved,
            AgentError::Configuration(value) => Self::Configuration(value),
            AgentError::ExecutionObservation {
                error,
                execution_result,
            } => Self::ExecutionObservation {
                error: Box::new((*error).into()),
                execution_result: execution_result
                    .map(|value| Box::new((*value).map(Into::into).map_err(Into::into))),
            },
            AgentError::MultipleOperationFailures {
                first_error,
                subsequent_error,
            } => Self::MultipleOperationFailures {
                first_error: Box::new((*first_error).into()),
                subsequent_error: Box::new((*subsequent_error).into()),
            },
            AgentError::OperationAndCleanupFailure {
                operation_error,
                cleanup_error,
            } => Self::OperationAndCleanupFailure {
                operation_error: Box::new((*operation_error).into()),
                cleanup_error: Box::new((*cleanup_error).into()),
            },
            AgentError::Scheduling(value) => Self::Scheduling(value.into()),
            AgentError::StorageDuringClose {
                error,
                cleanup_result,
            } => Self::StorageDuringClose {
                error: error.into(),
                cleanup_result: Box::new((*cleanup_result).map(Into::into).map_err(Into::into)),
            },
            AgentError::Unsupported(value) => Self::Unsupported(value),
            AgentError::UserFile(UserFileError::NotOffered) => Self::UserFileNotOffered,
            AgentError::UserFile(UserFileError::NotHeld) => Self::UserFileNotHeld,
            AgentError::UserFile(UserFileError::Unavailable) => Self::UserFileUnavailable,
            AgentError::UserFile(UserFileError::Mismatch) => Self::UserFileMismatch,
            AgentError::UserFile(UserFileError::Occupied) => Self::UserFileOccupied,
            AgentError::UserFile(UserFileError::Cancelled) => Self::UserFileCancelled,
            AgentError::UserFile(UserFileError::Audit) => Self::UserFileAudit,
            AgentError::UserFile(UserFileError::Uncertain) => Self::UserFileUncertain,
            AgentError::UserImage(UserImageError::Missing) => Self::UserImageMissing,
            AgentError::UserImage(UserImageError::Unavailable) => Self::UserImageUnavailable,
            AgentError::UserImage(UserImageError::Mismatch) => Self::UserImageMismatch,
            AgentError::ImageInputRefused(ImageInputRefusal::NotOffered) => {
                Self::ImageInputNotOffered
            }
            AgentError::ImageInputRefused(ImageInputRefusal::AgentDoesNotAccept) => {
                Self::ImageInputAgentDoesNotAccept
            }
            AgentError::ImageInputRefused(ImageInputRefusal::MediaType(media_type)) => {
                Self::ImageInputMediaType(media_type.into())
            }
            AgentError::ImageInputRefused(ImageInputRefusal::ImageTooLarge { size, max_bytes }) => {
                Self::ImageInputImageTooLarge { size, max_bytes }
            }
            AgentError::MessageTooLarge {
                encoded_bytes,
                max_bytes,
            } => Self::MessageTooLarge {
                encoded_bytes,
                max_bytes,
            },
            AgentError::InvalidInput(value) => Self::InvalidInput(value),
            AgentError::UnknownApp(UnknownApp::NoMcpToolCall) => Self::UnknownAppNoMcpToolCall,
            AgentError::UnknownApp(UnknownApp::DifferentMcpTool) => {
                Self::UnknownAppDifferentMcpTool
            }
            AgentError::Protocol(value) => Self::Protocol(value),
            AgentError::Transport(value) => Self::Transport(value),
            AgentError::AgentExited(exit) => Self::AgentExited(exit.into()),
            AgentError::Busy => Self::Busy,
            AgentError::ApprovalModeChanged => Self::ApprovalModeChanged,
            AgentError::Closed => Self::Closed,
            AgentError::AgentUnavailable => Self::AgentUnavailable,
            AgentError::SteeringUnconfirmed => Self::SteeringUnconfirmed,
            AgentError::RefusedAfterSave => Self::RefusedAfterSave,
            AgentError::AfterSaveUnavailable => Self::AfterSaveUnavailable,
            AgentError::StalePermission => Self::StalePermission,
            AgentError::Deadline => Self::Deadline,
            AgentError::StartupDeadline(step) => Self::StartupDeadline(step.into()),
            AgentError::Backpressure => Self::Backpressure,
            AgentError::CleanupUncertain => Self::CleanupUncertain,
            AgentError::AuditFailure => Self::AuditFailure,
            AgentError::AuditAndCleanupFailure => Self::AuditAndCleanupFailure,
            AgentError::PermissionAnswerDeliveryAndAuditFailure {
                delivery_error,
                cleanup_error,
            } => Self::PermissionAnswerDeliveryAndAuditFailure {
                delivery_error: Box::new((*delivery_error).into()),
                cleanup_error: cleanup_error.map(|error| Box::new((*error).into())),
            },
            AgentError::AuthenticationRequired { diagnostic } => Self::AuthenticationRequired {
                diagnostic: diagnostic.map(SavedProviderDiagnostic),
            },
            AgentError::ContextNotRestored { diagnostic } => Self::ContextNotRestored {
                diagnostic: diagnostic.map(SavedProviderDiagnostic),
            },
            AgentError::UsageLimitReached(limit) => {
                Self::UsageLimitReached(Box::new(SavedUsageLimit {
                    provider: limit.provider().into(),
                    kind: limit.kind().into(),
                    recovery: limit.recovery().into(),
                    resets_at_ms: limit.resets_at_ms(),
                    diagnostic: limit.diagnostic().cloned().map(SavedProviderDiagnostic),
                    plan: limit.plan().map(SavedAccountPlan::from),
                }))
            }
            AgentError::Provider { code, diagnostic } => Self::Provider {
                code,
                diagnostic: diagnostic.map(SavedProviderDiagnostic),
            },
            AgentError::BeforeInvocationHook(value) => Self::BeforeInvocationHook(value.into()),
            AgentError::AfterInvocationHooks {
                failures,
                execution_result,
            } => Self::AfterInvocationHooks {
                failures: failures.into_iter().map(Into::into).collect(),
                execution_result: Box::new((*execution_result).map(Into::into).map_err(Into::into)),
            },
            AgentError::Storage(value) => Self::Storage(value.into()),
            AgentError::StorageInitialization {
                error,
                cleanup_result,
            } => Self::StorageInitialization {
                error: error.into(),
                cleanup_result: Box::new((*cleanup_result).map(Into::into).map_err(Into::into)),
            },
            AgentError::StorageAfterExecution {
                error,
                execution_result,
            } => Self::StorageAfterExecution {
                error: error.into(),
                execution_result: Box::new((*execution_result).map(Into::into).map_err(Into::into)),
            },
        }
    }
}

#[derive(Serialize, Deserialize)]
pub(super) enum ScheduleError {
    Duplicate,
    Full,
    InvalidCapacity,
}
impl From<SchedulingError> for ScheduleError {
    fn from(value: SchedulingError) -> Self {
        match value {
            SchedulingError::Duplicate => Self::Duplicate,
            SchedulingError::Full => Self::Full,
            SchedulingError::InvalidCapacity => Self::InvalidCapacity,
        }
    }
}
impl From<ScheduleError> for SchedulingError {
    fn from(value: ScheduleError) -> Self {
        match value {
            ScheduleError::Duplicate => Self::Duplicate,
            ScheduleError::Full => Self::Full,
            ScheduleError::InvalidCapacity => Self::InvalidCapacity,
        }
    }
}

#[cfg(test)]
mod storage_failure_tests {
    use super::*;
    use crate::application::agent_execution::sessions::StorageShutdownFailure;

    #[test]
    fn shutdown_diagnostics_keep_both_causes_in_the_existing_codec() {
        let failure = StorageError::ShutdownFailures(Box::new(
            StorageShutdownFailure::new(StorageError::ReadWorkerPanicked, StorageError::Unresolved)
                .unwrap(),
        ));
        let encoded = serde_json::to_value(StorageFailure::from(failure.clone())).unwrap();
        assert_eq!(
            encoded,
            serde_json::json!({"ShutdownFailures": {
                "read": "ReadWorkerPanicked", "runtime": "Unresolved"
            }})
        );
        let restored: StorageFailure = serde_json::from_value(encoded).unwrap();
        assert_eq!(StorageError::try_from(restored).unwrap(), failure);
        assert!(serde_json::from_value::<StorageFailure>(serde_json::json!({
            "ShutdownFailures": {"read": "only one cause"}
        }))
        .is_err());
        assert!(serde_json::from_value::<StorageFailure>(serde_json::json!({
            "ShutdownFailures": {"read": "r", "runtime": "c", "success": true}
        }))
        .is_err());
    }

    #[test]
    fn another_version_is_saved_as_corrupt() {
        let encoded = serde_json::to_value(StorageFailure::from(StorageError::AnotherVersion {
            found: None,
        }))
        .unwrap();
        assert_eq!(encoded, serde_json::json!({"Corrupt": "record version"}));
        assert!(serde_json::from_value::<StorageFailure>(serde_json::json!({
            "AnotherVersion": {"found": null}
        }))
        .is_err());
    }

    #[test]
    fn a_store_failure_is_saved_as_io() {
        let encoded = serde_json::to_value(StorageFailure::from(StorageError::Store(
            "event identity points to a missing record".into(),
        )))
        .unwrap();
        assert_eq!(
            encoded,
            serde_json::json!({"Io": "event identity points to a missing record"})
        );
    }
}

#[cfg(test)]
mod unknown_app_tests {
    use super::*;

    #[test]
    fn an_unknown_app_keeps_which_it_was_in_the_codec() {
        for (refusal, tag) in [
            (UnknownApp::NoMcpToolCall, "UnknownAppNoMcpToolCall"),
            (UnknownApp::DifferentMcpTool, "UnknownAppDifferentMcpTool"),
        ] {
            let error = AgentError::UnknownApp(refusal);
            let encoded = serde_json::to_value(SavedError::from(error.clone())).unwrap();
            assert_eq!(encoded, serde_json::json!(tag));
            let restored: SavedError = serde_json::from_value(encoded).unwrap();
            assert_eq!(AgentError::try_from(restored).unwrap(), error);
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/infrastructure/session_storage/snapshot/stored_golden.rs"]
mod stored_golden;
