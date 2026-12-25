//! The protocol code each conversation error is answered with: the one
//! mapping, read by the wire when it answers and by the audit when it records
//! what an app's message was answered with (#390). The codes are the product
//! contract's, generated from the schema.
use super::{ConversationError, DeletionFailures};
use nessa_agent_domain::agent_execution::leases::LeaseRefusal;
use nessa_agent_engine::handles::{
    EvidenceFault, InputRefusal, ProviderFault, QueueError, RecoveryError, ReviewError, SendError,
    StartFault, StopError,
};
use nessa_agent_ports::agent_execution::{
    agents::{AgentError, AttachmentFailureCode, AttachmentPhase},
    providers::ImageInputRefusal,
    sessions::StorageError,
};
use nessa_product_values::shapes::SessionErrorCode;
use nessa_session_view::view::ConversationAgentExit;

pub fn agent_exit(error: &ConversationError) -> Option<ConversationAgentExit> {
    match error.cause() {
        ConversationError::Agent(
            AgentError::AgentExited(exit)
            | AgentError::AttachmentUnavailable(AttachmentPhase::Failed(
                AttachmentFailureCode::AgentExited(exit),
            )),
        ) => Some(ConversationAgentExit {
            code: exit.code,
            signal: exit.signal,
        }),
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
        // Everything was let go and only the evidence of it was lost, so there
        // is no cleanup left to retry: the answer is the lost record.
        ConversationError::AttachmentCleanup {
            storage_failures: 0,
            ..
        } => SessionErrorCode::AuditUnavailable,
        // The conversation did close; what failed is cleanup the caller can retry.
        ConversationError::AttachmentRelease(_) | ConversationError::AttachmentCleanup { .. } => {
            SessionErrorCode::AttachmentCleanupUnavailable
        }
        // The conversation did not close, which is what a caller must act on;
        // closing again also lets go of the uploads again. The release failure
        // stays in the typed error and the log, not in a second wire code.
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
        // Every other refusal was a remote host's answer (ADR 1417): the
        // workspace could not be had, worth asking again. Not
        // `agent_not_configured`, which names this gateway's own config.json.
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
        // Saved state this build cannot read and never will: the same answer
        // as an unreadable history, which no retry changes.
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
        ConversationError::AccessAboveCaller => SessionErrorCode::CapabilitiesRefused,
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
        | ConversationError::Storage(StorageError::IdentityMismatch)
        | ConversationError::Agent(AgentError::Storage(StorageError::IdentityMismatch)) => {
            SessionErrorCode::SessionSetupChanged
        }
        ConversationError::Audit => SessionErrorCode::AuditUnavailable,
        ConversationError::AdmissionEvidence(EvidenceFault::Audit) => {
            SessionErrorCode::AuditUnavailable
        }
        ConversationError::AdmissionEvidence(_) => SessionErrorCode::Unavailable,
        // A record this build cannot read will not become readable later.
        // `AnotherVersion` is that marker. `Corrupt` on this path is stored
        // data that does not decode. Opening that chat answers the permanent
        // code the panel already shows as can't-open. `Store` is the records
        // database, not those bytes, so it stays the retryable storage code
        // with every other storage failure. A fold race is `Io`, and a lease
        // someone else holds stays the retryable code.
        ConversationError::Storage(
            StorageError::Corrupt(_) | StorageError::AnotherVersion { .. },
        ) => SessionErrorCode::SessionUnreadable,
        ConversationError::Metadata | ConversationError::Storage(_) => {
            SessionErrorCode::Unavailable
        }
        ConversationError::Agent(error) => match error {
            AgentError::AttachmentUnavailable(
                AttachmentPhase::Waiting | AttachmentPhase::Starting | AttachmentPhase::Attached,
            ) => SessionErrorCode::Busy,
            AgentError::AttachmentUnavailable(AttachmentPhase::Failed(
                AttachmentFailureCode::AgentUnavailable,
            )) => SessionErrorCode::AgentUnavailable,
            AgentError::AttachmentUnavailable(AttachmentPhase::Failed(
                AttachmentFailureCode::ContextNotRestored,
            )) => SessionErrorCode::ContextNotRestored,
            AgentError::AttachmentUnavailable(AttachmentPhase::Failed(
                AttachmentFailureCode::AgentExited(_),
            )) => SessionErrorCode::AgentExited,
            AgentError::AttachmentUnavailable(
                AttachmentPhase::Absent | AttachmentPhase::Failed(_),
            )
            | AgentError::AttachmentAuthorizationStale => SessionErrorCode::AgentOperationFailed,
            AgentError::SubmissionConflict => SessionErrorCode::RequestReused,
            AgentError::SubmissionUnresolved => SessionErrorCode::SubmissionUnresolved,
            AgentError::SteeringUnconfirmed => SessionErrorCode::SteeringUnconfirmed,
            AgentError::Closed => SessionErrorCode::SessionClosed,
            AgentError::StalePermission => SessionErrorCode::StalePermission,
            // A message naming an app no earlier MCP tool call drew is a
            // request no conversation could take as it stands.
            AgentError::InvalidInput(_) | AgentError::UnknownApp(_) => {
                SessionErrorCode::InvalidRequest
            }
            // Refused before the message was accepted, so the caller still has it.
            // An agent that takes no images is the same fact whether this service
            // or the SDK's admission noticed it. An image outside the model's
            // limits, or a message too large for one frame, is a request this
            // gateway could never have delivered as it stands.
            // No images here, whichever layer noticed: the agent declined them,
            // or this model or binding offers none. One fact, one code.
            AgentError::ImageInputRefused(
                ImageInputRefusal::AgentDoesNotAccept | ImageInputRefusal::NotOffered,
            ) => SessionErrorCode::ImageInputUnsupported,
            AgentError::ImageInputRefused(
                ImageInputRefusal::MediaType(_) | ImageInputRefusal::ImageTooLarge { .. },
            )
            | AgentError::MessageTooLarge { .. } => SessionErrorCode::InvalidRequest,
            AgentError::UserImage(_) | AgentError::UserFile(_) => {
                SessionErrorCode::AttachmentUnavailable
            }
            AgentError::AuditFailure => SessionErrorCode::AuditUnavailable,
            // Startup never reaches the provider with input. This code carries
            // no claim that a later attachment attempt will succeed.
            AgentError::StartupDeadline(_) => SessionErrorCode::AgentStartupDeadline,
            // The provider answered that it needs signing in where the
            // conversation runs: no retry differs until someone signs it in.
            AgentError::AuthenticationRequired { .. } => SessionErrorCode::AgentSignInRequired,
            AgentError::AgentUnavailable => SessionErrorCode::AgentUnavailable,
            AgentError::ContextNotRestored { .. } => SessionErrorCode::ContextNotRestored,
            AgentError::AgentExited(_) => SessionErrorCode::AgentExited,
            // Saved state this gateway cannot read, which it will not be able
            // to read later either: the failure is cached and every later
            // command is answered from it without touching the provider again.
            // Its own code, because `agent_operation_failed` says nothing about
            // whether trying again could differ, and a panel that assumes it
            // could offers a retry that can only ever return this.
            // `IdentityMismatch` is answered above as a changed configuration,
            // which is what it means and already says "start a new one".
            AgentError::Storage(StorageError::Corrupt(_) | StorageError::AnotherVersion { .. }) => {
                SessionErrorCode::SessionUnreadable
            }
            // The records database, not this conversation's saved bytes.
            AgentError::Storage(StorageError::Store(_)) => SessionErrorCode::AgentOperationFailed,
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
        // Audit already named this with the protocol's code.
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

/// A delete that happened and did not finish. What is left to erase is what a
/// caller acts on — repeating the delete finishes it — unless the one thing
/// missing is evidence: a deletion record the sink did not take, which kept
/// the history too, or uploads let go without their records, where nothing is
/// left to erase and the answer is the lost record, as it is for `close`.
fn deletion_incomplete(failures: &DeletionFailures) -> SessionErrorCode {
    // Every field named, so a new one cannot be left out of this decision
    // without failing to compile.
    let DeletionFailures {
        background_tasks,
        stop,
        history,
        history_leased_elsewhere,
        provider,
        no_agent_slot,
        audit,
        attachments,
        summary,
        schedule,
        tombstone,
        artifacts,
        interrupted,
        another_attempt,
    } = failures;
    let evidence_only = background_tasks.is_none()
        && stop.is_none()
        && history.is_none()
        && !history_leased_elsewhere
        && provider.is_none()
        && !no_agent_slot
        && summary.is_none()
        && schedule.is_none()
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
