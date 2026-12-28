use super::{ConversationCaller, ConversationFuture};
use nessa_auth_ports::domain::PrincipalId;
use nessa_conversation_core::ConversationId;
use nessa_workspace_windows::WindowAction;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WindowControlVia {
    Agent {
        source: ConversationId,
        execution: String,
        call: String,
    },
    Session,
    App {
        acts_for: PrincipalId,
    },
}

impl WindowControlVia {
    pub fn owner<'a>(&'a self, caller: &'a ConversationCaller) -> &'a PrincipalId {
        match self {
            Self::App { acts_for } => acts_for,
            Self::Agent { .. } | Self::Session => &caller.principal_id,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WindowControlOutcome {
    Requested,
    Applied { revision: u64 },
    Unchanged { revision: u64 },
    Refused { code: String },
    Unconfirmed { code: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowControlAuditRecord {
    pub operation_id: String,
    pub caller: ConversationCaller,
    pub via: WindowControlVia,
    pub window_id: Option<String>,
    pub action: WindowAction,
    pub policies: Vec<String>,
    pub outcome: WindowControlOutcome,
}

pub trait WindowControlAudit: Send + Sync {
    fn record(&self, record: WindowControlAuditRecord) -> ConversationFuture<'_, ()>;
}
