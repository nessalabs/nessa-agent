//! A conversation's browser reads, bound to the local desktop.
//!
//! ```text
//! tool ──load conversation──▶ owner, mode, workspace, source
//!                               │
//!                               ▼
//!                         perform_browser_tool
//! ```
//!
//! The binding is the local gateway. A grant principal is refused inside
//! `perform_browser_tool` before the desktop is asked to describe.

use std::sync::Arc;

use nessa_auth::domain::OwnerRef;
use nessa_protocol::conversation::domain::ConversationApprovalMode;
use nessa_sdk::application::agent_execution::permissions::{IdlePermissionRules, PermissionRules};
use serde_json::Value;

use super::ConversationService;
use crate::application::{
    load_conversation, perform_browser_tool, AgentToolSource, BrowserAnswer,
    BrowserPolicyEvaluator, BrowserPorts, BrowserReadAudit, BrowserReadBridge, BrowserTurn,
    ConversationCaller, RulePrincipal,
};
use crate::domain::{ChatAccess, Conversation, GrantInitiator};

pub(super) struct BrowserReadBinding {
    bridge: Arc<dyn BrowserReadBridge>,
    audit: Arc<dyn BrowserReadAudit>,
    policy: Arc<dyn BrowserPolicyEvaluator>,
    gateway_local: bool,
}

impl ConversationService {
    /// Bind the desktop bridge, its audit, and the Cedar evaluator.
    ///
    /// `gateway_local` is true only for the gateway on this computer.
    pub fn bind_browser_reads(
        &self,
        bridge: Arc<dyn BrowserReadBridge>,
        audit: Arc<dyn BrowserReadAudit>,
        policy: Arc<dyn BrowserPolicyEvaluator>,
        gateway_local: bool,
    ) {
        let _ = self.inner.browser_reads.set(BrowserReadBinding {
            bridge,
            audit,
            policy,
            gateway_local,
        });
    }

    /// Run one built-in browser read for an admitted turn.
    pub async fn browser_tool(
        &self,
        admitted: &AgentToolSource,
        tool: &str,
        call: &str,
        arguments: Value,
    ) -> Result<BrowserAnswer, &'static str> {
        let Some(binding) = self.inner.browser_reads.get() else {
            return Err("browser_unavailable");
        };
        let caller = admitted.caller();
        let conversation = admitted.conversation().clone();
        let record = load_conversation(self.inner.metadata.as_ref(), &conversation)
            .await
            .map_err(|_| "browser_unavailable")?;
        let Some(record) = record else {
            return Err("not_found");
        };
        if record.deletion().is_some() {
            return Err("browser_forbidden");
        }
        let initiator = GrantInitiator::new(caller.principal_id.as_str(), &caller.surface_id, call)
            .ok_or("invalid_request")?;
        let workspace = self.workspace_of(&record).await;
        let source = record
            .agent()
            .map(|agent| agent.name().to_owned())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "agent".to_owned());
        let rules = self.inner.permission_rules.get().cloned();
        let idle = IdlePermissionRules;
        let rules: &dyn PermissionRules = match rules.as_ref() {
            Some(rules) => rules.as_ref(),
            None => &idle,
        };
        let ports = BrowserPorts {
            bridge: binding.bridge.as_ref(),
            audit: binding.audit.as_ref(),
            policy: binding.policy.as_ref(),
            rules,
        };
        let turn = BrowserTurn {
            principal: principal_of(&record, &caller),
            mode: chat_access(record.approval_mode()),
            workspace,
            source,
            gateway_local: binding.gateway_local,
            initiator,
            caller,
            conversation,
            execution: admitted.execution().to_owned(),
            call: call.to_owned(),
        };
        perform_browser_tool(&ports, &turn, tool, arguments).await
    }

    async fn workspace_of(&self, record: &Conversation) -> String {
        if let Ok(Some(id)) = self.channel_id_of(record.id()).await {
            if let Ok(Some(path)) = self.channel_folder(&id).await {
                return path.to_string_lossy().into_owned();
            }
        }
        record.id().to_string()
    }
}

fn principal_of(record: &Conversation, caller: &ConversationCaller) -> RulePrincipal {
    if caller.person.is_some() {
        return RulePrincipal::Grant;
    }
    match record.owner().subject() {
        OwnerRef::Person(owner) if owner == &caller.principal_id => RulePrincipal::Owner,
        _ => RulePrincipal::Grant,
    }
}

fn chat_access(mode: ConversationApprovalMode) -> ChatAccess {
    match mode {
        ConversationApprovalMode::Ask => ChatAccess::Ask,
        ConversationApprovalMode::Auto => ChatAccess::Auto,
        ConversationApprovalMode::Full => ChatAccess::Full,
    }
}
