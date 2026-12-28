use super::{AppCallPolicyEvaluator, ConversationFuture};
use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_domain::mcp_apps::{ListedTool, UiResource, UiResourceUri};
use nessa_auth_ports::{domain::OrganizationId, domain::PrincipalId};
use nessa_conversation_core::ConversationId;
use nessa_product_values::{limits::MCP_RESOURCE_TICKET_MS, shapes::SessionErrorCode};
use serde_json::Value;
use std::{future::Future, pin::Pin, sync::Arc};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct McpAppRef {
    pub execution_id: String,
    pub tool_id: String,
    pub instance_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum McpAppFailure {
    NoSession,
    SessionEnded,
    Unreachable,
    Unauthorized,
    InsufficientScope,
    TimedOut,
    Remote { code: i64, message: String },
    TooLarge,
    NotAnApp,
    Malformed,
    Busy,
}

pub type McpAppFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, McpAppFailure>> + Send + 'a>>;

pub trait McpApps: Send + Sync {
    fn listed_tool(
        &self,
        session: &SessionId,
        server: &str,
        name: &str,
    ) -> Result<Option<ListedTool>, McpAppFailure>;
    fn call_tool<'a>(
        &'a self,
        session: &'a SessionId,
        server: &'a str,
        name: &'a str,
        arguments: Option<Value>,
    ) -> McpAppFuture<'a, Value>;
    fn read_resource<'a>(
        &'a self,
        session: &'a SessionId,
        server: &'a str,
        uri: &'a UiResourceUri,
    ) -> McpAppFuture<'a, UiResource>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum McpAppAsk {
    CallTool { server: String, tool: String },
    ReadResource { server: String, uri: String },
    SendMessage { server: String },
    UpdateModelContext { server: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum McpAppInitiator {
    App {
        principal_id: PrincipalId,
        surface_id: String,
    },
    Person {
        principal_id: PrincipalId,
        surface_id: String,
        request_id: String,
    },
    System,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum McpAppWithdrawal {
    RequestCancelled,
    AppTornDown,
    ConversationEnded,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum McpAppOutcome {
    Answered { is_error: bool, bytes: usize },
    Failed(SessionErrorCode),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TicketEnd {
    Expired,
    AppReleased,
    ConversationEnded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContextDrop {
    Released,
    ConversationEnded,
    NotHeld,
    NotSent,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum McpAppAuditPhase {
    Refused(SessionErrorCode),
    Admitted,
    ApprovalRequested {
        permission_id: String,
    },
    Approved {
        permission_id: String,
    },
    AppTrusted {
        permission_id: String,
        kept: bool,
    },
    Denied {
        permission_id: String,
    },
    Expired {
        permission_id: String,
    },
    Withdrawn {
        permission_id: String,
        cause: McpAppWithdrawal,
    },
    Completed(McpAppOutcome),
    TicketIssued {
        ticket_digest: String,
        size: usize,
        sha256: String,
    },
    TicketRedeemed {
        ticket_digest: String,
    },
    TicketEnded {
        ticket_digest: String,
        cause: TicketEnd,
    },
    MessageSent {
        execution_id: String,
        code: Option<SessionErrorCode>,
    },
    MessageNotSent {
        execution_id: String,
        code: SessionErrorCode,
    },
    MessageUnresolved {
        execution_id: String,
        code: SessionErrorCode,
    },
    ContextHeld {
        bytes: usize,
    },
    ContextCleared,
    ContextDropped {
        cause: ContextDrop,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct McpAppAuditRecord {
    pub conversation_id: ConversationId,
    pub organization_id: OrganizationId,
    pub call_id: String,
    pub request_id: String,
    pub app: McpAppRef,
    pub ask: McpAppAsk,
    pub initiator: McpAppInitiator,
    pub phase: McpAppAuditPhase,
}

pub trait McpAppAudit: Send + Sync {
    fn record(&self, record: McpAppAuditRecord) -> ConversationFuture<'_, ()>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldResource {
    pub record: McpAppAuditRecord,
    pub bytes: Arc<[u8]>,
}
impl HeldResource {
    pub fn conversation_id(&self) -> &ConversationId {
        &self.record.conversation_id
    }
    pub fn app(&self) -> &McpAppRef {
        &self.record.app
    }
    pub fn audit_record(
        &self,
        phase: McpAppAuditPhase,
        initiator: McpAppInitiator,
    ) -> McpAppAuditRecord {
        McpAppAuditRecord {
            phase,
            initiator,
            ..self.record.clone()
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TicketRefusal {
    Capacity,
    Unavailable,
}

pub trait ResourceTickets: Send + Sync {
    fn issue(&self, resource: HeldResource) -> Result<String, TicketRefusal>;
    fn activate(&self, ticket: &str) -> Result<(), (TicketEnd, McpAppInitiator)>;
    fn discard(&self, ticket: &str);
    fn release_conversation(&self, conversation: &ConversationId, by: &McpAppInitiator);
    fn release_app(&self, conversation: &ConversationId, app: &McpAppRef, by: &McpAppInitiator);
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Redemption {
    pub resource: HeldResource,
    pub ticket_digest: nessa_mcp_servers::domain::ResourceTicketDigest,
}
impl Redemption {
    pub fn audit_record(&self) -> McpAppAuditRecord {
        self.resource.audit_record(
            McpAppAuditPhase::TicketRedeemed {
                ticket_digest: self.ticket_digest.to_hex(),
            },
            self.resource.record.initiator.clone(),
        )
    }
}

pub trait ResourceTicketRedeemer: Send + Sync {
    fn redeem(&self, ticket: &[u8]) -> Option<Redemption>;
}

pub const RESOURCE_TICKET_LIFETIME_MS: u64 = MCP_RESOURCE_TICKET_MS;
pub const MAX_HELD_RESOURCE_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_HELD_TICKETS: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum McpAppError {
    AppUnknown,
    ServerMismatch,
    ToolNotForApp,
    RequestTooLarge,
    SessionUnavailable,
    ApprovalDenied,
    ApprovalExpired,
    Cancelled,
    ResultTooLarge,
    TimedOut,
    Remote(Option<(i64, String)>),
    Busy,
    Unreachable,
    Unauthorized,
    InsufficientScope,
}
impl McpAppError {
    pub fn code(&self) -> SessionErrorCode {
        match self {
            Self::AppUnknown => SessionErrorCode::McpAppUnknown,
            Self::ServerMismatch => SessionErrorCode::McpServerMismatch,
            Self::ToolNotForApp => SessionErrorCode::McpToolNotForApp,
            Self::RequestTooLarge => SessionErrorCode::McpRequestTooLarge,
            Self::SessionUnavailable => SessionErrorCode::McpServerUnavailable,
            Self::ApprovalDenied => SessionErrorCode::McpApprovalDenied,
            Self::ApprovalExpired => SessionErrorCode::McpApprovalExpired,
            Self::Cancelled => SessionErrorCode::McpCancelled,
            Self::ResultTooLarge => SessionErrorCode::McpResultTooLarge,
            Self::TimedOut => SessionErrorCode::McpTimedOut,
            Self::Remote(_) => SessionErrorCode::McpRemoteError,
            Self::Busy => SessionErrorCode::Busy,
            Self::Unreachable => SessionErrorCode::McpUnreachable,
            Self::Unauthorized => SessionErrorCode::McpUnauthorized,
            Self::InsufficientScope => SessionErrorCode::McpInsufficientScope,
        }
    }
}
impl From<McpAppFailure> for McpAppError {
    fn from(failure: McpAppFailure) -> Self {
        match failure {
            McpAppFailure::NoSession | McpAppFailure::SessionEnded => Self::SessionUnavailable,
            McpAppFailure::TimedOut => Self::TimedOut,
            McpAppFailure::Remote { code, message } => Self::Remote(Some((code, message))),
            McpAppFailure::TooLarge => Self::ResultTooLarge,
            McpAppFailure::NotAnApp => Self::AppUnknown,
            McpAppFailure::Malformed => Self::Remote(None),
            McpAppFailure::Busy => Self::Busy,
            McpAppFailure::Unreachable => Self::Unreachable,
            McpAppFailure::Unauthorized => Self::Unauthorized,
            McpAppFailure::InsufficientScope => Self::InsufficientScope,
        }
    }
}

pub trait DroppedContexts: Send + Sync {
    fn context_dropped(&self, record: McpAppAuditRecord);
}

#[derive(Clone)]
pub struct McpAppPorts {
    pub apps: Arc<dyn McpApps>,
    pub audit: Arc<dyn McpAppAudit>,
    pub tickets: Arc<dyn ResourceTickets>,
    pub dropped: Arc<dyn DroppedContexts>,
    pub policy: Arc<dyn AppCallPolicyEvaluator>,
    pub trusted: Arc<dyn TrustedApps>,
}

pub trait TrustedApps: Send + Sync {
    fn trusts(&self, server: &str) -> bool;
    fn trust(&self, server: &str) -> Result<(), TrustNotKept>;
    fn trusted(&self) -> Vec<String>;
    fn untrust(&self, server: &str) -> Result<bool, TrustNotKept>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrustNotKept;
