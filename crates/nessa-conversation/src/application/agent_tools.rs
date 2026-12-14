//! Attribution and durable admission evidence for source-bound agent tools.
use super::{ConversationCaller, ConversationFuture};
use nessa_auth::domain::PrincipalId;
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::domain::agent_execution::executions::{AgentSource, ExecutionId};
use nessa_sdk::domain::agent_execution::leases::LeaseId;
use sha2::{Digest, Sha256};

/// Detached admissions one source conversation retains at once, across all its
/// tools. A cancelled response does not free this place; other sources are not
/// bounded by it, so the gateway's total grows with its agents.
pub const MAX_AGENT_TOOL_ADMISSIONS: usize = 8;
/// Waiting `subscribe` reads one source runs at once: half of its
/// connection's eight calls, so it keeps room for command and control calls.
pub const MAX_EVENT_READERS: usize = 4;

/// One gateway-verified source turn. Tool arguments cannot construct this value.
pub struct AgentToolSource {
    pub(super) caller: ConversationCaller,
    pub(super) source: ConversationId,
    pub(super) execution: ExecutionId,
    pub(super) lease: LeaseId,
    pub(super) asked_of: PrincipalId,
}
impl AgentToolSource {
    pub fn conversation(&self) -> &ConversationId {
        &self.source
    }
    pub fn execution(&self) -> &str {
        self.execution.as_str()
    }
    /// Source origin verified by this admission, for a target message or note.
    pub fn author(&self) -> Result<AgentSource, super::ConversationError> {
        AgentSource::new(self.source.to_string(), self.execution.clone())
            .map_err(|_| super::ConversationError::InvalidInput)
    }
    pub fn caller(&self) -> ConversationCaller {
        self.caller.clone()
    }
    /// Who this turn's questions are for: the person a share let start it,
    /// or the principal the turn acts as.
    pub fn asked_of(&self) -> &PrincipalId {
        &self.asked_of
    }
    /// This admission acting for one named step of its one audited command,
    /// for a tool whose command takes more than one durable effect
    /// (`create_thread`: the thread, then its first message). Each command
    /// store keys a command by its action id, so each step's action id is
    /// derived from the command's and the step's name: the same step of the
    /// same command is the same id on every retry.
    pub fn step_action(action_id: &str, step: &str) -> String {
        derived_id(&(action_id, step))
    }

    /// This source for one step of its command (see [`Self::step_action`]).
    pub fn step(&self, step: &str) -> Self {
        Self {
            caller: ConversationCaller {
                action_id: Self::step_action(&self.caller.action_id, step),
                ..self.caller.clone()
            },
            source: self.source.clone(),
            execution: self.execution.clone(),
            lease: self.lease.clone(),
            asked_of: self.asked_of.clone(),
        }
    }
}

/// The id derived from `parts`: the same parts are the same id on every
/// retry. Every id a tool call derives from its request comes from here.
pub fn derived_id(parts: &impl serde::Serialize) -> String {
    let digest = Sha256::digest(serde_json::to_vec(parts).expect("ids serialize"));
    let mut bytes = [0; 16];
    bytes.copy_from_slice(&digest[..16]);
    uuid::Uuid::from_bytes(bytes).to_string()
}

/// Logical caller identity and the scoped identity used by command/note owners.
/// Keeping both preserves attribution without changing existing retry namespaces.
pub struct AgentToolRequest {
    pub logical: String,
    pub command: String,
}

/// A decision before an agent tool reaches a target command or read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentToolAuditRecord {
    pub source: ConversationId,
    pub execution: String,
    pub lease: String,
    pub call: String,
    pub request: String,
    pub command: String,
    pub tool: String,
    pub target: Option<ConversationId>,
    pub principal: String,
    pub surface: String,
    pub owner_initiated: bool,
    pub allowed: bool,
    pub policies: Vec<String>,
    pub reason: Option<String>,
}

/// Persist admission before effects, independently of response delivery.
pub trait AgentToolAudit: Send + Sync {
    fn record(&self, record: AgentToolAuditRecord) -> ConversationFuture<'_, ()>;
}
