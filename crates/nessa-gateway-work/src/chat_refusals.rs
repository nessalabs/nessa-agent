use nessa_agent_ports::agent_execution::agents::{
    AgentError, AttachmentFailureCode, AttachmentPhase,
};
use nessa_conversation::application::{error_code, ConversationError, McpAppError};
use nessa_conversation::mcp_apps_wire::remote_details;
use nessa_gateway_frame::Refused;
use nessa_product_values::SharedRefusal;
use nessa_protocol::product::generated::{ConversationAgentExit, McpRemoteErrorDetails};
use nessa_protocol::product_contract::generated::ConversationErrorCode as Code;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatFailed {
    pub code: Code,
    pub remote: Option<McpRemoteErrorDetails>,
    pub exit: Option<ConversationAgentExit>,
    pub nothing_happened: bool,
}

impl ChatFailed {
    pub fn of(error: &ConversationError, nothing_happened: bool) -> Self {
        let cause = error.cause();
        Self {
            code: error_code(error),
            remote: match cause {
                ConversationError::McpApp(McpAppError::Remote(Some((code, message)))) => {
                    remote_details(*code, message)
                }
                _ => None,
            },
            exit: agent_exit(cause),
            nothing_happened,
        }
    }
}

fn agent_exit(cause: &ConversationError) -> Option<ConversationAgentExit> {
    let ConversationError::Agent(
        AgentError::AgentExited(exit)
        | AgentError::AttachmentUnavailable(AttachmentPhase::Failed(
            AttachmentFailureCode::AgentExited(exit),
        )),
    ) = cause
    else {
        return None;
    };
    Some(ConversationAgentExit {
        code: exit.code.map(i64::from),
        signal: exit.signal.and_then(|signal| u64::try_from(signal).ok()),
    })
}

pub(crate) trait Told: Sized {
    fn told(failed: &ChatFailed) -> Option<Self>;
}

pub(crate) fn refused<E: Told>(failed: ChatFailed) -> Refused<E> {
    let code = failed.code;
    match (E::told(&failed), failed.nothing_happened) {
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
                "a method that opens a chat was refused with a code its method does not list"
            );
            SharedRefusal::Unavailable
        }
    }
}

macro_rules! told {
    ($($error:ident { $($name:ident)* } $(=> [$kept:ident: $detailed:ident])?)*) => {$(
        impl $crate::chat_refusals::Told for $error {
            fn told(failed: &$crate::chat_refusals::ChatFailed) -> Option<Self> {
                use nessa_protocol::product_contract::generated::ConversationErrorCode as Code;
                match failed.code {
                    $(Code::$name => Some(Self::$name),)*
                    $(Code::$detailed => Some(Self::$detailed(failed.$kept.clone())),)?
                    _ => None,
                }
            }
        }
    )*};
}

macro_rules! told_of_an_opened_chat {
    ($($error:ident { $($name:ident)* } $(=> [$kept:ident: $detailed:ident])?)*) => {
        $crate::chat_refusals::told! {$(
            $error {
                ConversationNotFound ConversationDeleted ConversationStorageUnavailable
                ConversationStateUnreadable ConversationConfigurationChanged
                ConversationCapacity ConversationClosed AuditUnavailable
                ApprovalModeUncertain ApprovalRequestConflict AgentUnsupported AgentNotConfigured
                AgentUnavailable AgentOperationFailed ModelUnavailable ModelNotOfferedByProvider
                ApprovalModeUnavailable SandboxUnavailable
                DeferredSourceUnavailable DeferredSourceChanged
                EnvironmentNotConfigured EnvironmentUnavailable
                $($name)*
            } $(=> [$kept: $detailed])?
        )*}
    };
}

pub(crate) use {told, told_of_an_opened_chat};
