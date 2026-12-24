//! The protocol code each conversation error is answered with: the one
//! mapping, read by the wire when it answers and by the audit when it records
//! what an app's message was answered with (#390). The codes are the product
//! contract's, generated from the schema.
use super::{ConversationError, DeletionFailures};
use nessa_agent_domain::agent_execution::leases::LeaseRefusal;
use nessa_agent_ports::agent_execution::{
    agents::{AgentError, AttachmentFailureCode, AttachmentPhase},
    providers::ImageInputRefusal,
    sessions::StorageError,
};
use nessa_product_values::shapes::ConversationErrorCode;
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
        _ => None,
    }
}

pub fn error_code(error: &ConversationError) -> ConversationErrorCode {
    match error {
        ConversationError::InvalidInput
        | ConversationError::CatalogueInvalidRequest
        | ConversationError::Library(_) => ConversationErrorCode::InvalidRequest,
        ConversationError::ImagesUnsupported => ConversationErrorCode::ImageInputUnsupported,
        ConversationError::AttachmentNotFound => ConversationErrorCode::AttachmentNotFound,
        ConversationError::ArtifactNotFound => ConversationErrorCode::ArtifactNotFound,
        ConversationError::MethodUnavailable => ConversationErrorCode::MethodUnavailable,
        ConversationError::StaleVersion => ConversationErrorCode::StaleVersion,
        ConversationError::ReplaceRequired => ConversationErrorCode::ReplaceRequired,
        ConversationError::EditNotFound => ConversationErrorCode::EditNotFound,
        ConversationError::EditAmbiguous => ConversationErrorCode::EditAmbiguous,
        ConversationError::NotADocument => ConversationErrorCode::NotADocument,
        ConversationError::VersionCap => ConversationErrorCode::VersionCap,
        ConversationError::Quota => ConversationErrorCode::Quota,
        ConversationError::OutputsFull => ConversationErrorCode::OutputsFull,
        ConversationError::CommentTargetGone => ConversationErrorCode::CommentTargetGone,
        ConversationError::CommentsFull => ConversationErrorCode::Quota,
        ConversationError::CommentRateLimited => ConversationErrorCode::RateLimited,
        // Everything was let go and only the evidence of it was lost, so there
        // is no cleanup left to retry: the answer is the lost record.
        ConversationError::AttachmentCleanup {
            storage_failures: 0,
            ..
        } => ConversationErrorCode::AuditUnavailable,
        // The conversation did close; what failed is cleanup the caller can retry.
        ConversationError::AttachmentRelease(_) | ConversationError::AttachmentCleanup { .. } => {
            ConversationErrorCode::AttachmentCleanupUnavailable
        }
        // The conversation did not close, which is what a caller must act on;
        // closing again also lets go of the uploads again. The release failure
        // stays in the typed error and the log, not in a second wire code.
        ConversationError::CloseIncomplete { agent, .. } => error_code(agent),
        ConversationError::NotFound => ConversationErrorCode::ConversationNotFound,
        ConversationError::DeferredSourceUnavailable => {
            ConversationErrorCode::DeferredSourceUnavailable
        }
        ConversationError::DeferredSourceChanged => ConversationErrorCode::DeferredSourceChanged,
        ConversationError::Deleted => ConversationErrorCode::ConversationDeleted,
        ConversationError::ShareTargetNotPaired => ConversationErrorCode::ShareTargetNotPaired,
        ConversationError::CapabilitiesRefused { .. } => ConversationErrorCode::CapabilitiesRefused,
        ConversationError::ShareGrantChanged => ConversationErrorCode::ShareGrantChanged,
        ConversationError::IdempotencyConflict | ConversationError::OrgLinkStale => {
            ConversationErrorCode::IdempotencyConflict
        }
        ConversationError::MessageQuotaExceeded => ConversationErrorCode::MessageQuotaExceeded,
        ConversationError::DrivePolicyUnenforceable => {
            ConversationErrorCode::DrivePolicyUnenforceable
        }
        ConversationError::Revoked => ConversationErrorCode::Revoked,
        ConversationError::RevokedAfterSave => ConversationErrorCode::RevokedAfterSave,
        ConversationError::UnavailableAfterSave => ConversationErrorCode::UnavailableAfterSave,
        ConversationError::DeletionIncomplete(failures) => deletion_incomplete(failures),
        ConversationError::AgentNotConfigured => ConversationErrorCode::AgentNotConfigured,
        ConversationError::ChannelNotFound => ConversationErrorCode::ChannelNotFound,
        ConversationError::ProfileRequired => ConversationErrorCode::ProfileRequired,
        ConversationError::ProfileNotUsable => ConversationErrorCode::ProfileNotUsable,
        ConversationError::ModelAccountMissing => ConversationErrorCode::ModelAccountMissing,
        ConversationError::OwnerRequired => ConversationErrorCode::OwnerRequired,
        ConversationError::AgentUnsupported => ConversationErrorCode::AgentUnsupported,
        ConversationError::AgentUnavailable => ConversationErrorCode::AgentUnavailable,
        ConversationError::LeaseRefused(LeaseRefusal::SandboxUnavailable) => {
            ConversationErrorCode::SandboxUnavailable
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
        ) => ConversationErrorCode::EnvironmentUnavailable,
        ConversationError::EnvironmentNotConfigured | ConversationError::PlaceRefused(_) => {
            ConversationErrorCode::EnvironmentNotConfigured
        }
        // Saved state this build cannot read and never will: the same answer
        // as an unreadable history, which no retry changes.
        ConversationError::LeaseUnreadable | ConversationError::PlacementUnreadable => {
            ConversationErrorCode::ConversationStateUnreadable
        }
        ConversationError::ModelUnavailable => ConversationErrorCode::ModelUnavailable,
        ConversationError::ModelNotOfferedByProvider => {
            ConversationErrorCode::ModelNotOfferedByProvider
        }
        ConversationError::ApprovalModeUnavailable => {
            ConversationErrorCode::ApprovalModeUnavailable
        }
        ConversationError::RequestConflict => ConversationErrorCode::ApprovalRequestConflict,
        ConversationError::ChildCreationRefused(cause) | ConversationError::AfterItBegan(cause) => {
            error_code(cause)
        }
        ConversationError::TurnRunning => ConversationErrorCode::TurnRunning,
        ConversationError::SandboxResetDenied => ConversationErrorCode::SandboxResetDenied,
        ConversationError::AskChanged => ConversationErrorCode::StalePermission,
        ConversationError::AskNotSettled => ConversationErrorCode::AskNotSettled,
        ConversationError::ExplainWindowExpired => ConversationErrorCode::ExplainWindowExpired,
        ConversationError::RuleNotFound => ConversationErrorCode::RuleNotFound,
        ConversationError::RuleStale => ConversationErrorCode::RuleStale,
        ConversationError::StaleRuleBasis(_) => ConversationErrorCode::StaleRuleBasis,
        ConversationError::RuleLimitReached => ConversationErrorCode::RuleLimitReached,
        ConversationError::RuleQuestionNotAllowed => ConversationErrorCode::RuleQuestionNotAllowed,
        ConversationError::AskNotReturned => ConversationErrorCode::AskNotReturned,
        ConversationError::SelectionChanged => ConversationErrorCode::SelectionChanged,
        ConversationError::SelectionNotApplied { code } => *code,
        ConversationError::ModelChangeNotApplied => ConversationErrorCode::ModelChangeNotApplied,
        ConversationError::ModelChangeUncertain => ConversationErrorCode::ModelChangeUncertain,
        ConversationError::ApprovalModeNotApplied => ConversationErrorCode::ApprovalModeNotApplied,
        ConversationError::ApprovalModeUncertain => ConversationErrorCode::ApprovalModeUncertain,
        ConversationError::AccessAboveCaller => ConversationErrorCode::CapabilitiesRefused,
        ConversationError::Capacity | ConversationError::ThreadLimit => {
            ConversationErrorCode::ConversationCapacity
        }
        ConversationError::PrincipalLimitReached => ConversationErrorCode::AppLimitReached,
        ConversationError::PrincipalFenced => ConversationErrorCode::Revoked,
        ConversationError::Unavailable
        | ConversationError::Retirement(_)
        | ConversationError::RetirementAdmission { .. } => {
            ConversationErrorCode::TemporarilyUnavailable
        }
        ConversationError::CatalogueIdentityChanged
        | ConversationError::RevisionChanged
        | ConversationError::Storage(StorageError::IdentityMismatch)
        | ConversationError::Agent(AgentError::Storage(StorageError::IdentityMismatch)) => {
            ConversationErrorCode::ConversationConfigurationChanged
        }
        ConversationError::Audit => ConversationErrorCode::AuditUnavailable,
        ConversationError::AdmissionEvidence { audit: Some(_), .. } => {
            ConversationErrorCode::AuditUnavailable
        }
        ConversationError::AdmissionEvidence {
            audit: None,
            storage: Some(_),
        } => ConversationErrorCode::ConversationStorageUnavailable,
        ConversationError::AdmissionEvidence {
            audit: None,
            storage: None,
        } => ConversationErrorCode::AgentOperationFailed,
        // A record this build cannot read will not become readable later.
        // `AnotherVersion` is that marker. `Corrupt` on this path is stored
        // data that does not decode. Opening that chat answers the permanent
        // code the panel already shows as can't-open. `Store` is the records
        // database, not those bytes, so it stays the retryable storage code
        // with every other storage failure. A fold race is `Io`, and a lease
        // someone else holds stays the retryable code.
        ConversationError::Storage(
            StorageError::Corrupt(_) | StorageError::AnotherVersion { .. },
        ) => ConversationErrorCode::ConversationStateUnreadable,
        ConversationError::Metadata | ConversationError::Storage(_) => {
            ConversationErrorCode::ConversationStorageUnavailable
        }
        ConversationError::Agent(error) => match error {
            AgentError::AttachmentUnavailable(
                AttachmentPhase::Waiting | AttachmentPhase::Starting | AttachmentPhase::Attached,
            ) => ConversationErrorCode::TemporarilyUnavailable,
            AgentError::AttachmentUnavailable(AttachmentPhase::Failed(
                AttachmentFailureCode::AgentUnavailable,
            )) => ConversationErrorCode::AgentUnavailable,
            AgentError::AttachmentUnavailable(AttachmentPhase::Failed(
                AttachmentFailureCode::ContextNotRestored,
            )) => ConversationErrorCode::ContextNotRestored,
            AgentError::AttachmentUnavailable(AttachmentPhase::Failed(
                AttachmentFailureCode::AgentExited(_),
            )) => ConversationErrorCode::AgentExited,
            AgentError::AttachmentUnavailable(
                AttachmentPhase::Absent | AttachmentPhase::Failed(_),
            )
            | AgentError::AttachmentAuthorizationStale => {
                ConversationErrorCode::AgentOperationFailed
            }
            AgentError::SubmissionConflict => ConversationErrorCode::SubmissionConflict,
            AgentError::SubmissionUnresolved => ConversationErrorCode::SubmissionUnresolved,
            AgentError::SteeringUnconfirmed => ConversationErrorCode::SteeringUnconfirmed,
            AgentError::Closed => ConversationErrorCode::ConversationClosed,
            AgentError::StalePermission => ConversationErrorCode::StalePermission,
            // A message naming an app no earlier MCP tool call drew is a
            // request no conversation could take as it stands.
            AgentError::InvalidInput(_) | AgentError::UnknownApp(_) => {
                ConversationErrorCode::InvalidRequest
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
            ) => ConversationErrorCode::ImageInputUnsupported,
            AgentError::ImageInputRefused(
                ImageInputRefusal::MediaType(_) | ImageInputRefusal::ImageTooLarge { .. },
            )
            | AgentError::MessageTooLarge { .. } => ConversationErrorCode::InvalidRequest,
            AgentError::UserImage(_) | AgentError::UserFile(_) => {
                ConversationErrorCode::AttachmentUnavailable
            }
            AgentError::AuditFailure => ConversationErrorCode::AuditUnavailable,
            // Startup never reaches the provider with input. This code carries
            // no claim that a later attachment attempt will succeed.
            AgentError::StartupDeadline(_) => ConversationErrorCode::AgentStartupDeadline,
            // The provider answered that it needs signing in where the
            // conversation runs: no retry differs until someone signs it in.
            AgentError::AuthenticationRequired { .. } => ConversationErrorCode::AgentSignInRequired,
            AgentError::AgentUnavailable => ConversationErrorCode::AgentUnavailable,
            AgentError::ContextNotRestored { .. } => ConversationErrorCode::ContextNotRestored,
            AgentError::AgentExited(_) => ConversationErrorCode::AgentExited,
            // Saved state this gateway cannot read, which it will not be able
            // to read later either: the failure is cached and every later
            // command is answered from it without touching the provider again.
            // Its own code, because `agent_operation_failed` says nothing about
            // whether trying again could differ, and a panel that assumes it
            // could offers a retry that can only ever return this.
            // `IdentityMismatch` is answered above as a changed configuration,
            // which is what it means and already says "start a new one".
            AgentError::Storage(StorageError::Corrupt(_) | StorageError::AnotherVersion { .. }) => {
                ConversationErrorCode::ConversationStateUnreadable
            }
            // The records database, not this conversation's saved bytes.
            AgentError::Storage(StorageError::Store(_)) => {
                ConversationErrorCode::AgentOperationFailed
            }
            _ => ConversationErrorCode::AgentOperationFailed,
        },
        ConversationError::PermissionAnswer { error, .. } => {
            error_code(&ConversationError::Agent(error.clone()))
        }
        // Audit already named this with the protocol's code.
        ConversationError::McpApp(error) => error.code(),
    }
}

/// A delete that happened and did not finish. What is left to erase is what a
/// caller acts on — repeating the delete finishes it — unless the one thing
/// missing is evidence: a deletion record the sink did not take, which kept
/// the history too, or uploads let go without their records, where nothing is
/// left to erase and the answer is the lost record, as it is for `close`.
fn deletion_incomplete(failures: &DeletionFailures) -> ConversationErrorCode {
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
        ConversationErrorCode::AuditUnavailable
    } else {
        ConversationErrorCode::ConversationErasureIncomplete
    }
}

#[cfg(test)]
#[path = "../../tests/conversation/error_code.rs"]
mod tests;
