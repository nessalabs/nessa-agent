use nessa_gateway_frame::Refused;
use nessa_product_values::SharedRefusal;
use nessa_protocol::product::generated::McpRemoteErrorDetails;
use nessa_protocol::product_contract::generated::ConversationErrorCode as Code;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatFailed {
    pub code: Code,
    pub remote: Option<McpRemoteErrorDetails>,
    pub nothing_happened: bool,
}

pub(crate) trait Told: Sized {
    fn told(code: Code, remote: Option<McpRemoteErrorDetails>) -> Option<Self>;
}

pub(crate) fn refused<E: Told>(failed: ChatFailed) -> Refused<E> {
    let ChatFailed {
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
                "a method that opens a chat was refused with a code its method does not list"
            );
            SharedRefusal::Unavailable
        }
    }
}

macro_rules! told {
    ($($error:ident { $($name:ident)* } $(=> $remote:ident)?)*) => {$(
        impl $crate::chat_refusals::Told for $error {
            fn told(
                code: nessa_protocol::product_contract::generated::ConversationErrorCode,
                _remote: Option<nessa_protocol::product::generated::McpRemoteErrorDetails>,
            ) -> Option<Self> {
                use nessa_protocol::product_contract::generated::ConversationErrorCode as Code;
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
            } $(=> $remote)?
        )*}
    };
}

pub(crate) use {told, told_of_an_opened_chat};
