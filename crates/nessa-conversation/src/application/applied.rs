use super::{error_code, ConversationError};
use nessa_product_values::Applied;
use nessa_protocol::product::generated::ProductMethod;
use nessa_protocol::product_contract::generated::ConversationErrorCode;
use nessa_sdk::application::agent_execution::permissions::PermissionSelectionState;

pub fn applied(command: ProductMethod, error: &ConversationError) -> Applied {
    if refused_before_acting(command, error) {
        Applied::No
    } else {
        Applied::Unknown
    }
}

fn refused_before_acting(command: ProductMethod, error: &ConversationError) -> bool {
    use ConversationErrorCode as Code;
    let code = error_code(error);
    match (command, error) {
        (
            ProductMethod::ConversationSetModel | ProductMethod::ConversationSwitchAgent,
            ConversationError::SelectionNotApplied { .. },
        ) => return true,
        (
            ProductMethod::ConversationAnswer,
            ConversationError::PermissionAnswer { selection, .. },
        ) => return *selection == PermissionSelectionState::Pending,
        (
            ProductMethod::ConversationSend | ProductMethod::ConversationSteer,
            ConversationError::AskChanged,
        ) => return true,
        (
            ProductMethod::ConversationClose,
            ConversationError::Agent(_) | ConversationError::CloseIncomplete { .. },
        )
        | (ProductMethod::ConversationSetApprovalMode, ConversationError::Agent(_)) => {
            return false
        }
        _ => {}
    }
    match command {
        ProductMethod::ConversationDelete => {
            matches!(code, Code::ConversationNotFound | Code::IdempotencyConflict)
        }
        ProductMethod::ConversationStop => {
            matches!(code, Code::InvalidRequest | Code::CapabilitiesRefused)
        }
        ProductMethod::ConversationFork => {
            comes_before_the_work(code)
                && !matches!(code, Code::ProfileRequired | Code::ProfileNotUsable)
        }
        ProductMethod::ConversationCreate
        | ProductMethod::ConversationSend
        | ProductMethod::ConversationSteer
        | ProductMethod::ConversationMessage
        | ProductMethod::ConversationSetModel
        | ProductMethod::ConversationSwitchAgent
        | ProductMethod::ConversationSetApprovalMode
        | ProductMethod::ConversationStartFresh
        | ProductMethod::ConversationReorder
        | ProductMethod::ConversationRemove
        | ProductMethod::ConversationAnswer
        | ProductMethod::ConversationAnswerQuestion
        | ProductMethod::ConversationCancel
        | ProductMethod::ConversationClose
        | ProductMethod::ConversationRename
        | ProductMethod::ConversationArchive
        | ProductMethod::ConversationUnarchive
        | ProductMethod::ConversationShare
        | ProductMethod::ConversationUnshare
        | ProductMethod::McpCallTool
        | ProductMethod::McpReadResource
        | ProductMethod::McpSendMessage
        | ProductMethod::McpUpdateModelContext
        | ProductMethod::McpReleaseApp => comes_before_the_work(code),
        _ => false,
    }
}

fn comes_before_the_work(code: ConversationErrorCode) -> bool {
    use ConversationErrorCode as Code;
    match code {
        Code::AgentNotConfigured
        | Code::AgentUnsupported
        | Code::AgentUnavailable
        | Code::ContextNotRestored
        | Code::ConversationsNotConfigured
        | Code::InvalidRequest
        | Code::AgentStartupDeadline
        | Code::AgentExited
        | Code::AgentSignInRequired
        | Code::ConversationNotFound
        | Code::ChannelNotFound
        | Code::ConversationCapacity
        | Code::ImageInputUnsupported
        | Code::AttachmentNotFound
        | Code::AttachmentUnavailable
        | Code::ModelUnavailable
        | Code::ModelNotOfferedByProvider
        | Code::ApprovalModeUnavailable
        | Code::ApprovalRequestConflict
        | Code::ModelChangeNotApplied
        | Code::SelectionChanged
        | Code::TurnRunning
        | Code::SandboxUnavailable
        | Code::EnvironmentNotConfigured
        | Code::EnvironmentUnavailable
        | Code::ConversationStateUnreadable
        | Code::DeferredSourceUnavailable
        | Code::DeferredSourceChanged
        | Code::ConversationDeleted
        | Code::ShareTargetNotPaired
        | Code::CapabilitiesRefused
        | Code::ShareGrantChanged
        | Code::ShareCommentOnly
        | Code::IdempotencyConflict
        | Code::MessageQuotaExceeded
        | Code::DrivePolicyUnenforceable
        | Code::Revoked
        | Code::AppLimitReached
        | Code::ProfileRequired
        | Code::ProfileNotUsable
        | Code::ModelAccountMissing
        | Code::OwnerRequired
        | Code::SandboxResetDenied
        | Code::AskNotSettled
        | Code::ExplainWindowExpired
        | Code::MethodUnavailable
        | Code::McpAppUnknown
        | Code::McpServerMismatch
        | Code::McpToolNotForApp
        | Code::McpRequestTooLarge
        | Code::McpApprovalDenied
        | Code::McpApprovalExpired
        | Code::McpCancelled
        | Code::McpUnauthorized
        | Code::McpUnreachable
        | Code::McpInsufficientScope
        | Code::RuleNotFound
        | Code::RuleStale
        | Code::StaleRuleBasis
        | Code::RuleLimitReached
        | Code::RuleQuestionNotAllowed
        | Code::AskNotReturned => true,
        Code::UnknownMethod
        | Code::ConversationClosed
        | Code::ConversationConfigurationChanged
        | Code::ConversationStorageUnavailable
        | Code::TemporarilyUnavailable
        | Code::AuditUnavailable
        | Code::SubmissionConflict
        | Code::SubmissionUnresolved
        | Code::RevokedAfterSave
        | Code::UnavailableAfterSave
        | Code::SteeringUnconfirmed
        | Code::ArtifactNotFound
        | Code::StaleVersion
        | Code::ReplaceRequired
        | Code::EditNotFound
        | Code::EditAmbiguous
        | Code::NotADocument
        | Code::VersionCap
        | Code::Quota
        | Code::OutputsFull
        | Code::CommentTargetGone
        | Code::RateLimited
        | Code::StalePermission
        | Code::AgentOperationFailed
        | Code::AttachmentCapacity
        | Code::AttachmentStorageUnavailable
        | Code::AttachmentCleanupUnavailable
        | Code::UploadTicketInvalid
        | Code::UploadFailed
        | Code::UnsupportedImage
        | Code::ImageTooLarge
        | Code::ConversationErasureIncomplete
        | Code::ApprovalModeNotApplied
        | Code::ApprovalModeUncertain
        | Code::ModelChangeUncertain
        | Code::McpSessionUnavailable
        | Code::McpTimedOut
        | Code::McpRemoteError
        | Code::McpResultTooLarge => false,
    }
}

#[cfg(test)]
#[path = "../../tests/conversation/applied.rs"]
mod tests;
