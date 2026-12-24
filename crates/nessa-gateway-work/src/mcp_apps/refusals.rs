use nessa_contract_work::methods::{
    McpAppsCallToolError, McpAppsGetResourceError, McpAppsReleaseError, McpAppsSendMessageError,
    McpAppsSetModelContextError,
};

use crate::chat_refusals::{told, told_of_an_opened_chat};

told_of_an_opened_chat! {
    McpAppsCallToolError {
        McpAppUnknown McpServerMismatch McpCancelled
        McpToolNotForApp McpRequestTooLarge McpApprovalDenied McpApprovalExpired
        McpServerUnavailable McpTimedOut McpResultTooLarge
        McpUnreachable McpUnauthorized McpInsufficientScope
    } => [remote: McpRemoteError]
    McpAppsGetResourceError {
        McpAppUnknown McpServerMismatch McpCancelled
        McpServerUnavailable McpTimedOut McpResultTooLarge
        McpUnreachable McpUnauthorized McpInsufficientScope
    } => [remote: McpRemoteError]
    McpAppsSendMessageError {
        McpAppUnknown McpServerMismatch McpCancelled
        McpRequestTooLarge McpApprovalDenied McpApprovalExpired TurnRunning
        RequestReused SubmissionUnresolved ApprovalModeNotApplied ModelChangeUncertain
        ContextNotRestored
        ProfileRequired ProfileNotUsable ModelAccountMissing PluginLimitReached Revoked
    } => [exit: AgentExited]
    McpAppsSetModelContextError {
        McpAppUnknown McpServerMismatch McpCancelled
        McpRequestTooLarge
    }
}

told! {
    McpAppsReleaseError {
        SessionNotFound SessionDeleted Unavailable
        SessionSetupChanged
    }
}
