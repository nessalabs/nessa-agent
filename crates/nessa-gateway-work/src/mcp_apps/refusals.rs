use nessa_gateway_frame::Refused;
use nessa_product_values::SharedRefusal;
use nessa_protocol::product::generated::McpRemoteErrorDetails;
use nessa_protocol::product::methods::{
    McpCallToolError, McpReadResourceError, McpReleaseAppError, McpSendMessageError,
    McpUpdateModelContextError,
};
use nessa_protocol::product_contract::generated::ConversationErrorCode as Code;

use super::CallFailed;

pub(super) trait Told: Sized {
    fn told(code: Code, remote: Option<McpRemoteErrorDetails>) -> Option<Self>;
}

pub(super) fn refused<E: Told>(failed: CallFailed) -> Refused<E> {
    let CallFailed {
        code,
        remote,
        nothing_happened,
    } = failed;
    match (E::told(code, remote), nothing_happened) {
        (Some(error), true) => Refused::Because(error),
        (Some(error), false) => Refused::Unknown(error),
        (None, true) => Refused::Shared(shared(code)),
        (None, false) => Refused::UnknownShared(shared(code)),
    }
}

fn shared(code: Code) -> SharedRefusal {
    match code {
        Code::InvalidRequest => SharedRefusal::InvalidRequest,
        Code::TemporarilyUnavailable => SharedRefusal::Unavailable,
        code => {
            tracing::warn!(
                code = code.as_str(),
                "a plugin window's call was refused with a code its method does not list"
            );
            SharedRefusal::Unavailable
        }
    }
}

macro_rules! told {
    ($($error:ident { $($name:ident)* } $(=> $remote:ident)?)*) => {$(
        impl Told for $error {
            fn told(code: Code, _remote: Option<McpRemoteErrorDetails>) -> Option<Self> {
                match code {
                    $(Code::$name => Some(Self::$name),)*
                    $(Code::$remote => Some(Self::$remote(_remote)),)?
                    _ => None,
                }
            }
        }
    )*};
}

macro_rules! told_of_an_opened_chat {
    ($($error:ident { $($name:ident)* } $(=> $remote:ident)?)*) => {
        told! {$(
            $error {
                ConversationNotFound ConversationDeleted ConversationStorageUnavailable
                ConversationStateUnreadable ConversationConfigurationChanged
                ConversationCapacity ConversationClosed AuditUnavailable
                ApprovalModeUncertain ApprovalRequestConflict AgentUnsupported AgentNotConfigured
                AgentUnavailable AgentStartupDeadline AgentSignInRequired AgentExited
                AgentOperationFailed ContextNotRestored ModelUnavailable SandboxUnavailable
                EnvironmentNotConfigured EnvironmentUnavailable
                McpAppUnknown McpServerMismatch McpCancelled
                $($name)*
            } $(=> $remote)?
        )*}
    };
}

told_of_an_opened_chat! {
    McpCallToolError {
        McpToolNotForApp McpRequestTooLarge McpApprovalDenied McpApprovalExpired
        McpSessionUnavailable McpTimedOut McpResultTooLarge
        McpUnreachable McpUnauthorized McpInsufficientScope
    } => McpRemoteError
    McpReadResourceError {
        McpSessionUnavailable McpTimedOut McpResultTooLarge
        McpUnreachable McpUnauthorized McpInsufficientScope
    } => McpRemoteError
    McpSendMessageError {
        McpRequestTooLarge McpApprovalDenied McpApprovalExpired TurnRunning
        SubmissionConflict SubmissionUnresolved ModelNotOfferedByProvider
        ProfileRequired ProfileNotUsable ModelAccountMissing AppLimitReached Revoked
    }
    McpUpdateModelContextError {
        McpRequestTooLarge
    }
}

told! {
    McpReleaseAppError {
        ConversationNotFound ConversationDeleted ConversationStorageUnavailable
    }
}
