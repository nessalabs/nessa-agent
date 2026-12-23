use nessa_protocol::product::methods::{
    McpCallToolError, McpReadResourceError, McpReleaseAppError, McpSendMessageError,
    McpUpdateModelContextError,
};

use crate::chat_refusals::{told, told_of_an_opened_chat};

told_of_an_opened_chat! {
    McpCallToolError {
        McpAppUnknown McpServerMismatch McpCancelled
        McpToolNotForApp McpRequestTooLarge McpApprovalDenied McpApprovalExpired
        McpSessionUnavailable McpTimedOut McpResultTooLarge
        McpUnreachable McpUnauthorized McpInsufficientScope
    } => [remote: McpRemoteError]
    McpReadResourceError {
        McpAppUnknown McpServerMismatch McpCancelled
        McpSessionUnavailable McpTimedOut McpResultTooLarge
        McpUnreachable McpUnauthorized McpInsufficientScope
    } => [remote: McpRemoteError]
    McpSendMessageError {
        McpAppUnknown McpServerMismatch McpCancelled
        McpRequestTooLarge McpApprovalDenied McpApprovalExpired TurnRunning
        SubmissionConflict SubmissionUnresolved ApprovalModeNotApplied ModelChangeUncertain
        ContextNotRestored
        ProfileRequired ProfileNotUsable ModelAccountMissing AppLimitReached Revoked
    } => [exit: AgentExited]
    McpUpdateModelContextError {
        McpAppUnknown McpServerMismatch McpCancelled
        McpRequestTooLarge
    }
}

told! {
    McpReleaseAppError {
        ConversationNotFound ConversationDeleted ConversationStorageUnavailable
        ConversationConfigurationChanged
    }
}
