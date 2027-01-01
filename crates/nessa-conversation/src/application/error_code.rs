use super::{BaseRefused, ConversationError, DeletionFailures, SavedStartProblem, StopCause};
use nessa_agent_domain::agent_execution::leases::LeaseRefusal;
use nessa_agent_engine::handles::{
    CloseError, EvidenceFault, InputRefusal, ProviderFault, QueueError, RecoveryError, ReviewError,
    SendError, StartFault, StopError,
};
use nessa_agent_ports::agent_execution::{providers::ImageInputRefusal, sessions::StorageError};
use nessa_product_values::shapes::SessionErrorCode;
use nessa_session_view::view::ConversationAgentExit;

pub fn agent_exit(error: &ConversationError) -> Option<ConversationAgentExit> {
    match error.cause() {
        ConversationError::Start(StartFault::Provider(ProviderFault::Exited(exit))) => {
            Some(ConversationAgentExit {
                code: exit.code,
                signal: exit.signal,
            })
        }
        _ => None,
    }
}

pub fn error_code(error: &ConversationError) -> SessionErrorCode {
    match error {
        ConversationError::InvalidInput
        | ConversationError::CatalogueInvalidRequest
        | ConversationError::Library(_) => SessionErrorCode::InvalidRequest,
        ConversationError::ImagesUnsupported => SessionErrorCode::ImageInputUnsupported,
        ConversationError::AttachmentNotFound => SessionErrorCode::AttachmentNotFound,
        ConversationError::ArtifactNotFound => SessionErrorCode::ArtifactNotFound,
        ConversationError::MethodUnavailable => SessionErrorCode::NotSupported,
        ConversationError::StaleVersion => SessionErrorCode::RevisionMoved,
        ConversationError::ReplaceRequired => SessionErrorCode::ReplaceRequired,
        ConversationError::EditNotFound => SessionErrorCode::EditNotFound,
        ConversationError::EditAmbiguous => SessionErrorCode::EditAmbiguous,
        ConversationError::NotADocument => SessionErrorCode::NotADocument,
        ConversationError::VersionCap => SessionErrorCode::VersionLimitReached,
        ConversationError::Quota => SessionErrorCode::ArtifactLimitReached,
        ConversationError::OutputsFull => SessionErrorCode::OutputLimitReached,
        ConversationError::CommentTargetGone => SessionErrorCode::CommentTargetGone,
        ConversationError::CommentsFull => SessionErrorCode::ArtifactLimitReached,
        ConversationError::CommentRateLimited => SessionErrorCode::RateLimited,
        ConversationError::AttachmentCleanup {
            storage_failures: 0,
            ..
        } => SessionErrorCode::AuditUnavailable,
        ConversationError::AttachmentRelease(_) | ConversationError::AttachmentCleanup { .. } => {
            SessionErrorCode::AttachmentCleanupUnavailable
        }
        ConversationError::CloseIncomplete { agent, .. } => error_code(agent),
        ConversationError::NotFound => SessionErrorCode::SessionNotFound,
        ConversationError::DeferredSourceUnavailable => SessionErrorCode::DeferredSourceUnavailable,
        ConversationError::DeferredSourceChanged => SessionErrorCode::DeferredSourceChanged,
        ConversationError::Deleted => SessionErrorCode::SessionDeleted,
        ConversationError::ShareTargetNotPaired => SessionErrorCode::DeviceNotPaired,
        ConversationError::CapabilitiesRefused { .. } => SessionErrorCode::CapabilitiesRefused,
        ConversationError::ShareGrantChanged => SessionErrorCode::RevisionMoved,
        ConversationError::IdempotencyConflict | ConversationError::OrgLinkStale => {
            SessionErrorCode::RequestReused
        }
        ConversationError::MessageQuotaExceeded => SessionErrorCode::NoteLimitReached,
        ConversationError::DrivePolicyUnenforceable => SessionErrorCode::DrivePolicyUnenforceable,
        ConversationError::Revoked => SessionErrorCode::Revoked,
        ConversationError::RevokedAfterSave => SessionErrorCode::RevokedAfterSave,
        ConversationError::UnavailableAfterSave => SessionErrorCode::UnavailableAfterSave,
        ConversationError::DeletionIncomplete(failures) => deletion_incomplete(failures),
        ConversationError::AgentNotConfigured => SessionErrorCode::AgentNotConfigured,
        ConversationError::ChannelNotFound => SessionErrorCode::ProjectNotFound,
        ConversationError::ProfileRequired => SessionErrorCode::ProfileRequired,
        ConversationError::ProfileNotUsable => SessionErrorCode::ProfileNotUsable,
        ConversationError::ModelAccountMissing => SessionErrorCode::ModelAccountMissing,
        ConversationError::OwnerRequired => SessionErrorCode::OwnerRequired,
        ConversationError::AgentUnsupported => SessionErrorCode::AgentUnsupported,
        ConversationError::AgentUnavailable => SessionErrorCode::AgentUnavailable,
        ConversationError::LeaseRefused(LeaseRefusal::SandboxUnavailable) => {
            SessionErrorCode::SandboxUnavailable
        }
        ConversationError::LeaseRefused(
            LeaseRefusal::EnvironmentUnreachable
            | LeaseRefusal::EnvironmentBusy
            | LeaseRefusal::AgentUnavailable
            | LeaseRefusal::EnvironmentNotGranted
            | LeaseRefusal::EnvironmentVersionMismatch
            | LeaseRefusal::EnvironmentPlatformUnsupported
            | LeaseRefusal::EnvironmentInstallFailed,
        ) => SessionErrorCode::EnvironmentUnavailable,
        ConversationError::EnvironmentNotConfigured | ConversationError::PlaceRefused(_) => {
            SessionErrorCode::EnvironmentNotConfigured
        }
        ConversationError::SavedStart(problem) => match problem {
            SavedStartProblem::NotFound => SessionErrorCode::DefinitionNotFound,
            SavedStartProblem::NotUsable => SessionErrorCode::DefinitionNotUsable,
            SavedStartProblem::Unavailable => SessionErrorCode::Unavailable,
        },
        ConversationError::BaseRefused(refused) => match refused {
            BaseRefused::NotARepository => SessionErrorCode::NotARepository,
            BaseRefused::BranchNotFound => SessionErrorCode::BranchNotFound,
            BaseRefused::FolderOnOtherBranch => SessionErrorCode::FolderOnOtherBranch,
            BaseRefused::NotMade | BaseRefused::LeftBehind => SessionErrorCode::OwnCopyNotMade,
        },
        ConversationError::LeaseUnreadable | ConversationError::PlacementUnreadable => {
            SessionErrorCode::SessionUnreadable
        }
        ConversationError::ModelUnavailable => SessionErrorCode::ModelUnavailable,
        ConversationError::ModelNotOfferedByProvider => SessionErrorCode::ModelNotOfferedByProvider,
        ConversationError::ApprovalModeUnavailable => SessionErrorCode::ApprovalModeUnavailable,
        ConversationError::RequestConflict => SessionErrorCode::RequestReused,
        ConversationError::ChildCreationRefused(cause) | ConversationError::AfterItBegan(cause) => {
            error_code(cause)
        }
        ConversationError::TurnRunning => SessionErrorCode::TurnRunning,
        ConversationError::SandboxResetDenied => SessionErrorCode::SandboxResetDenied,
        ConversationError::AskChanged => SessionErrorCode::StalePermission,
        ConversationError::ViewChanged => SessionErrorCode::ViewChanged,
        ConversationError::ScorecardMoved => SessionErrorCode::Moved,
        ConversationError::AskNotSettled => SessionErrorCode::AskNotSettled,
        ConversationError::ExplainWindowExpired => SessionErrorCode::ExplainWindowExpired,
        ConversationError::RuleNotFound => SessionErrorCode::RuleNotFound,
        ConversationError::RuleStale => SessionErrorCode::RevisionMoved,
        ConversationError::StaleRuleBasis(_) => SessionErrorCode::RuleBasisMoved,
        ConversationError::RuleLimitReached => SessionErrorCode::RuleLimitReached,
        ConversationError::RuleQuestionNotAllowed => SessionErrorCode::RuleQuestionNotAllowed,
        ConversationError::AskNotReturned => SessionErrorCode::AskNotReturned,
        ConversationError::SelectionChanged => SessionErrorCode::SelectionChanged,
        ConversationError::SelectionNotApplied { code } => *code,
        ConversationError::ModelChangeNotApplied => SessionErrorCode::ModelChangeNotApplied,
        ConversationError::ModelChangeUncertain => SessionErrorCode::ModelChangeUncertain,
        ConversationError::ApprovalModeNotApplied => SessionErrorCode::ApprovalModeNotApplied,
        ConversationError::ApprovalModeUncertain => SessionErrorCode::ApprovalModeUncertain,
        ConversationError::AccessAboveCaller
        | ConversationError::WaitsForPerson
        | ConversationError::OwnWordsOnly => SessionErrorCode::CapabilitiesRefused,
        ConversationError::Capacity | ConversationError::ThreadLimit => {
            SessionErrorCode::SessionLimitReached
        }
        ConversationError::PrincipalLimitReached => SessionErrorCode::PluginLimitReached,
        ConversationError::PrincipalFenced => SessionErrorCode::Revoked,
        ConversationError::Unavailable
        | ConversationError::Retirement(_)
        | ConversationError::RetirementAdmission { .. } => SessionErrorCode::Busy,
        ConversationError::CatalogueIdentityChanged
        | ConversationError::RevisionChanged
        | ConversationError::Storage(StorageError::IdentityMismatch) => {
            SessionErrorCode::SessionSetupChanged
        }
        ConversationError::Audit => SessionErrorCode::AuditUnavailable,
        ConversationError::AdmissionEvidence(EvidenceFault::Audit) => {
            SessionErrorCode::AuditUnavailable
        }
        ConversationError::AdmissionEvidence(_) => SessionErrorCode::Unavailable,
        ConversationError::Storage(
            StorageError::Corrupt(_) | StorageError::AnotherVersion { .. },
        ) => SessionErrorCode::SessionUnreadable,
        ConversationError::Metadata | ConversationError::Storage(_) => {
            SessionErrorCode::Unavailable
        }
        ConversationError::AgentKept(fault) => match fault.first() {
            StopCause::Close(CloseError::Unrecorded {
                missing: EvidenceFault::Audit,
                ..
            })
            | StopCause::Decline {
                missing: Some(EvidenceFault::Audit),
                ..
            } => SessionErrorCode::AuditUnavailable,
            StopCause::GatewayStopping => SessionErrorCode::SessionClosed,
            _ => SessionErrorCode::AgentOperationFailed,
        },
        ConversationError::Closed => SessionErrorCode::SessionClosed,
        ConversationError::IdTaken => SessionErrorCode::RequestReused,
        ConversationError::Unresolved => SessionErrorCode::SubmissionUnresolved,
        ConversationError::Refused(why) => refused_input(why),
        ConversationError::Start(why) => not_started(why),
        ConversationError::Send(error) => match &**error {
            SendError::NotSaved { why, .. } => not_kept(why),
            SendError::Unanswered => SessionErrorCode::SteeringUnconfirmed,
            _ => SessionErrorCode::AgentOperationFailed,
        },
        ConversationError::Queue(error) => match error {
            QueueError::Invalid(_) => SessionErrorCode::InvalidRequest,
            QueueError::Unrecorded(EvidenceFault::Audit) => SessionErrorCode::AuditUnavailable,
            _ => SessionErrorCode::AgentOperationFailed,
        },
        ConversationError::Recovery(error) => match &**error {
            RecoveryError::NotSaved(why) => not_kept(why),
            RecoveryError::Unrecorded {
                missing: EvidenceFault::Audit,
                ..
            } => SessionErrorCode::AuditUnavailable,
            _ => SessionErrorCode::AgentOperationFailed,
        },
        ConversationError::Stop(error) => match error {
            StopError::Unrecorded(EvidenceFault::Audit) => SessionErrorCode::AuditUnavailable,
            _ => SessionErrorCode::AgentOperationFailed,
        },
        ConversationError::PermissionAnswer(error) | ConversationError::Review(error) => {
            match error {
                ReviewError::NotWaiting => SessionErrorCode::StalePermission,
                ReviewError::Invalid(_) => SessionErrorCode::InvalidRequest,
                ReviewError::Unrecorded { .. } => SessionErrorCode::AuditUnavailable,
                _ => SessionErrorCode::AgentOperationFailed,
            }
        }
        ConversationError::McpApp(error) => error.code(),
    }
}

fn refused_input(why: &InputRefusal) -> SessionErrorCode {
    match why {
        InputRefusal::Image(
            ImageInputRefusal::AgentDoesNotAccept | ImageInputRefusal::NotOffered,
        ) => SessionErrorCode::ImageInputUnsupported,
        InputRefusal::ImageBytes(_) | InputRefusal::File(_) => {
            SessionErrorCode::AttachmentUnavailable
        }
        _ => SessionErrorCode::InvalidRequest,
    }
}

fn not_kept(why: &StorageError) -> SessionErrorCode {
    match why {
        StorageError::IdentityMismatch => SessionErrorCode::SessionSetupChanged,
        StorageError::Corrupt(_) | StorageError::AnotherVersion { .. } => {
            SessionErrorCode::SessionUnreadable
        }
        _ => SessionErrorCode::AgentOperationFailed,
    }
}

fn not_started(why: &StartFault) -> SessionErrorCode {
    match why {
        StartFault::NotOffered => SessionErrorCode::AgentUnavailable,
        StartFault::Input(why) => refused_input(why),
        StartFault::Store(why) => not_kept(why),
        StartFault::Provider(ProviderFault::SignIn { .. }) => SessionErrorCode::AgentSignInRequired,
        StartFault::Provider(ProviderFault::Exited(_)) => SessionErrorCode::AgentExited,
        StartFault::TookTooLong(_) => SessionErrorCode::AgentStartupDeadline,
        StartFault::ContextNotRestored { .. } => SessionErrorCode::ContextNotRestored,
        StartFault::Unrecorded(EvidenceFault::Audit) => SessionErrorCode::AuditUnavailable,
        StartFault::Closed => SessionErrorCode::SessionClosed,
        _ => SessionErrorCode::AgentOperationFailed,
    }
}

fn deletion_incomplete(failures: &DeletionFailures) -> SessionErrorCode {
    let DeletionFailures {
        background_tasks,
        services,
        stop,
        history,
        history_leased_elsewhere,
        provider,
        no_agent_slot,
        audit,
        attachments,
        summary,
        schedule,
        side_chats,
        tombstone,
        artifacts,
        interrupted,
        another_attempt,
    } = failures;
    let evidence_only = background_tasks.is_none()
        && services.is_none()
        && stop.is_none()
        && history.is_none()
        && !history_leased_elsewhere
        && provider.is_none()
        && !no_agent_slot
        && summary.is_none()
        && schedule.is_none()
        && side_chats.is_none()
        && tombstone.is_none()
        && artifacts.is_none()
        && !interrupted
        && !another_attempt
        && matches!(
            attachments,
            None | Some(ConversationError::AttachmentCleanup {
                storage_failures: 0,
                ..
            })
        );
    if audit.is_some() || (evidence_only && attachments.is_some()) {
        SessionErrorCode::AuditUnavailable
    } else {
        SessionErrorCode::SessionEraseIncomplete
    }
}

#[cfg(test)]
#[path = "../../tests/conversation/error_code.rs"]
mod tests;
