use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::domain::OwnerRef;
use nessa_protocol::conversation::domain::ConversationApprovalMode;
use nessa_sdk::application::agent_execution::permissions::{
    ActionContext, IdlePermissionRules, PermissionRules,
};
use serde_json::{json, Value};

use super::ConversationService;
use crate::application::app_reviews::{
    fits, new_review_id, ReviewAnswerer, ReviewAsk, ReviewEnd, APP_REVIEW_DEADLINE,
};
use crate::application::{
    load_conversation, perform_browser_tool, AgentToolSource, BrowserAnswer,
    BrowserPolicyEvaluator, BrowserPorts, BrowserReadAudit, BrowserReadBridge, BrowserReadReview,
    BrowserTurn, ConversationCaller, McpAppRef, ReadAnswerer, ReadReviewAnswer, ReadReviewShown,
    RulePrincipal,
};
use crate::domain::{ChatAccess, Conversation, GrantInitiator};

pub(super) struct BrowserReadBinding {
    bridge: Arc<dyn BrowserReadBridge>,
    audit: Arc<dyn BrowserReadAudit>,
    policy: Arc<dyn BrowserPolicyEvaluator>,
    gateway_local: bool,
}

impl ConversationService {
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
        let review = LiveReadReview {
            service: self.clone(),
        };
        let ports = BrowserPorts {
            bridge: binding.bridge.as_ref(),
            audit: binding.audit.as_ref(),
            policy: binding.policy.as_ref(),
            rules,
            review: &review,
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

struct LiveReadReview {
    service: ConversationService,
}

#[async_trait]
impl BrowserReadReview for LiveReadReview {
    async fn ask(&self, turn: &BrowserTurn, shown: ReadReviewShown) -> ReadReviewAnswer {
        let Some(live) = self.service.live(&turn.conversation).await else {
            return ReadReviewAnswer::NotShown {
                cause: "conversation_not_running",
            };
        };
        let ask = if shown.tab.is_some() {
            ReviewAsk::BrowserRead
        } else {
            ReviewAsk::BrowserTabs
        };
        let arguments = match &shown.tab {
            Some(tab) => json!({"site": shown.sites.first(), "tab": tab}),
            None => json!({"sites": shown.sites}),
        }
        .to_string();
        let app = McpAppRef {
            execution_id: turn.execution.clone(),
            tool_id: turn.call.clone(),
            instance_id: "nessa-agents".to_owned(),
        };
        let review = new_review_id();
        if !fits(&review, ask, &app, "nessa-agents", shown.tool, &arguments) {
            return ReadReviewAnswer::NotShown { cause: "too_large" };
        }
        let Ok(waiting) = live.app_reviews.open(
            live.app_epoch,
            review,
            ask,
            &app,
            "nessa-agents",
            shown.tool,
            &arguments,
        ) else {
            return ReadReviewAnswer::NotShown {
                cause: "not_opened",
            };
        };
        read_answer(waiting.ended(APP_REVIEW_DEADLINE).await)
    }
}

pub(super) fn read_answer(end: ReviewEnd) -> ReadReviewAnswer {
    let answerer = |by: &ReviewAnswerer| {
        ActionContext::new(by.principal_id.as_str(), &by.surface_id, &by.request_id)
            .ok()
            .map(|context| ReadAnswerer {
                by: context,
                owner: by.owner,
            })
    };
    let unattributed = ReadReviewAnswer::Ended {
        cause: "answer_unattributed",
    };
    match end {
        ReviewEnd::AllowedForApp(by) => {
            answerer(&by).map_or(unattributed, |by| ReadReviewAnswer::AllowSite { by })
        }
        ReviewEnd::Allowed(by) => {
            answerer(&by).map_or(unattributed, |by| ReadReviewAnswer::Allow { by })
        }
        ReviewEnd::Denied(by) => {
            answerer(&by).map_or(unattributed, |by| ReadReviewAnswer::Deny { by })
        }
        ReviewEnd::Expired => ReadReviewAnswer::Ended { cause: "expired" },
        ReviewEnd::Withdrawn { .. } => ReadReviewAnswer::Ended { cause: "withdrawn" },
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

#[cfg(test)]
#[path = "../../../tests/conversation/browser_read_answer.rs"]
mod answer_tests;
