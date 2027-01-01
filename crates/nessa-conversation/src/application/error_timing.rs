use super::{error_code, BaseRefused, ConversationError};
use nessa_product_values::shapes::SessionErrorCode;

impl ConversationError {
    pub(crate) fn sounds_early(&self) -> bool {
        !matches!(self, Self::AfterItBegan(_)) && comes_before_the_work(self)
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

pub fn comes_before_the_work(error: &ConversationError) -> bool {
    use SessionErrorCode as Code;
    if matches!(
        error,
        ConversationError::StaleVersion
            | ConversationError::IdTaken
            | ConversationError::BaseRefused(BaseRefused::LeftBehind)
    ) {
        return false;
    }
    match error_code(error) {
        Code::AgentNotConfigured
        | Code::AgentUnsupported
        | Code::AgentUnavailable
        | Code::ContextNotRestored
        | Code::NotSupported
        | Code::InvalidRequest
        | Code::AgentStartupDeadline
        | Code::AgentExited
        | Code::AgentSignInRequired
        | Code::SessionNotFound
        | Code::ProjectNotFound
        | Code::NotARepository
        | Code::BranchNotFound
        | Code::FolderOnOtherBranch
        | Code::OwnCopyNotMade
        | Code::SessionLimitReached
        | Code::ImageInputUnsupported
        | Code::AttachmentNotFound
        | Code::AttachmentUnavailable
        | Code::ModelUnavailable
        | Code::ModelNotOfferedByProvider
        | Code::ApprovalModeUnavailable
        | Code::RequestReused
        | Code::ModelChangeNotApplied
        | Code::SelectionChanged
        | Code::ViewChanged
        | Code::TurnRunning
        | Code::SandboxUnavailable
        | Code::EnvironmentNotConfigured
        | Code::DefinitionNotFound
        | Code::DefinitionNotUsable
        | Code::EnvironmentUnavailable
        | Code::SessionUnreadable
        | Code::DeferredSourceUnavailable
        | Code::DeferredSourceChanged
        | Code::SessionDeleted
        | Code::DeviceNotPaired
        | Code::CapabilitiesRefused
        | Code::RevisionMoved
        | Code::ShareCommentOnly
        | Code::NoteLimitReached
        | Code::DrivePolicyUnenforceable
        | Code::Revoked
        | Code::PluginLimitReached
        | Code::ProfileRequired
        | Code::ProfileNotUsable
        | Code::ModelAccountMissing
        | Code::OwnerRequired
        | Code::SandboxResetDenied
        | Code::AskNotSettled
        | Code::ExplainWindowExpired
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
        | Code::RuleBasisMoved
        | Code::RuleLimitReached
        | Code::RuleQuestionNotAllowed
        | Code::AskNotReturned => true,
        Code::SessionClosed
        | Code::SessionSetupChanged
        | Code::Unavailable
        | Code::Busy
        | Code::AuditUnavailable
        | Code::SubmissionUnresolved
        | Code::RevokedAfterSave
        | Code::UnavailableAfterSave
        | Code::SteeringUnconfirmed
        | Code::ArtifactNotFound
        | Code::ReplaceRequired
        | Code::EditNotFound
        | Code::EditAmbiguous
        | Code::NotADocument
        | Code::VersionLimitReached
        | Code::ArtifactLimitReached
        | Code::OutputLimitReached
        | Code::CommentTargetGone
        | Code::RateLimited
        | Code::StalePermission
        | Code::AgentOperationFailed
        | Code::AttachmentLimitReached
        | Code::AttachmentCleanupUnavailable
        | Code::UploadTicketInvalid
        | Code::UploadFailed
        | Code::UnsupportedImage
        | Code::ImageTooLarge
        | Code::SessionEraseIncomplete
        | Code::ApprovalModeNotApplied
        | Code::ApprovalModeUncertain
        | Code::ModelChangeUncertain
        | Code::McpServerUnavailable
        | Code::McpTimedOut
        | Code::McpRemoteError
        | Code::McpResultTooLarge
        | Code::Moved => false,
    }
}
