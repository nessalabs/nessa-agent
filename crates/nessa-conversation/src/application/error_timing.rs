use super::{error_code, ConversationError};
use nessa_protocol::product_contract::generated::ConversationErrorCode;

impl ConversationError {
    pub(crate) fn sounds_early(&self) -> bool {
        !matches!(self, Self::AfterItBegan(_)) && comes_before_the_work(error_code(self))
    }

    pub(crate) fn after_it_began(self) -> Self {
        if self.sounds_early() {
            Self::AfterItBegan(Box::new(self))
        } else {
            self
        }
    }

    pub(crate) fn once_it_happened(self) -> Self {
        match self {
            Self::AfterItBegan(_) => self,
            error => Self::AfterItBegan(Box::new(error)),
        }
    }

    pub fn cause(&self) -> &Self {
        match self {
            Self::AfterItBegan(cause) => cause.cause(),
            error => error,
        }
    }
}

pub fn comes_before_the_work(code: ConversationErrorCode) -> bool {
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
