use std::sync::Arc;

use async_trait::async_trait;
use nessa_agent_ports::agent_execution::permissions::{IdlePermissionRules, PermissionRules};
use nessa_auth_ports::domain::OwnerRef;
use nessa_session_view::domain::ConversationApprovalMode;
use serde_json::Value;
use tokio::sync::watch;

use super::super::ConversationService;
use super::browser_card::{ask_browser_card, browser_tool, BrowserCard};
use crate::application::app_reviews::ReviewAsk;
use crate::application::{
    load_conversation, perform_browser_tool, AgentToolSource, BrowserAnswer, BrowserAnswered,
    BrowserAudit, BrowserCardAnswer, BrowserFailed, BrowserPolicyEvaluator, BrowserPorts,
    BrowserReadBridge, BrowserReadReview, BrowserTurn, ChatAccessNow, ConversationCaller,
    ConversationError, ConversationFuture, ConversationRepository, ReadReviewShown, RulePrincipal,
};
use crate::domain::{ChatAccess, Conversation, GrantInitiator};
use nessa_conversation_core::ConversationId;
use nessa_session_view::view::ConversationBrowserAsk;

pub(in crate::application::service) struct BrowserReadBinding {
    bridge: Arc<dyn BrowserReadBridge>,
    audit: Arc<dyn BrowserAudit>,
    policy: Arc<dyn BrowserPolicyEvaluator>,
    gateway_local: bool,
}

impl ConversationService {
    pub fn bind_browser_reads(
        &self,
        bridge: Arc<dyn BrowserReadBridge>,
        audit: Arc<dyn BrowserAudit>,
        policy: Arc<dyn BrowserPolicyEvaluator>,
        gateway_local: bool,
    ) {
        assert!(
            self.inner
                .tools
                .browser_reads
                .set(BrowserReadBinding {
                    bridge,
                    audit,
                    policy,
                    gateway_local,
                })
                .is_ok(),
            "browser_reads wired once"
        );
    }

    pub async fn browser_tool(
        &self,
        admitted: &AgentToolSource,
        tool: &str,
        call: &str,
        arguments: Value,
        stop: watch::Receiver<bool>,
    ) -> Result<BrowserAnswer, BrowserFailed> {
        let Some(binding) = self.inner.tools.browser_reads.get() else {
            return Err("browser_unavailable".into());
        };
        let caller = admitted.caller();
        let conversation = admitted.conversation().clone();
        let record = load_conversation(self.inner.metadata.as_ref(), &conversation)
            .await
            .map_err(|_| BrowserFailed::from("browser_unavailable"))?;
        let Some(record) = record else {
            return Err("not_found".into());
        };
        if record.deletion().is_some() {
            return Err("browser_forbidden".into());
        }
        let initiator = GrantInitiator::new(caller.principal_id.as_str(), &caller.surface_id, call)
            .ok_or(BrowserFailed::from("invalid_request"))?;
        let (workspace, source) = self.rule_scope(&record).await;
        let rules = self.inner.permission_rules.get().cloned();
        let idle = IdlePermissionRules;
        let rules: &dyn PermissionRules = match rules.as_ref() {
            Some(rules) => rules.as_ref(),
            None => &idle,
        };
        let review = LiveReadReview {
            service: self.clone(),
            stop,
        };
        let access = StoredChatAccess {
            repository: Arc::clone(&self.inner.metadata),
            conversation: conversation.clone(),
        };
        let ports = BrowserPorts {
            bridge: binding.bridge.as_ref(),
            audit: binding.audit.as_ref(),
            policy: binding.policy.as_ref(),
            rules,
            review: &review,
            access: &access,
        };
        let turn = BrowserTurn {
            answered: BrowserAnswered::default(),
            principal: principal_of(&record, &caller),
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

    pub(in crate::application::service) async fn rule_scope(
        &self,
        record: &Conversation,
    ) -> (String, String) {
        let source = record
            .agent()
            .map(|agent| agent.name().to_owned())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "agent".to_owned());
        if let Ok(Some(id)) = self.channel_id_of(record.id()).await {
            if let Ok(Some(path)) = self.channel_folder(&id).await {
                return (path.to_string_lossy().into_owned(), source);
            }
        }
        (record.id().to_string(), source)
    }
}

pub(in crate::application::service) struct StoredChatAccess {
    pub(in crate::application::service) repository: Arc<dyn ConversationRepository>,
    pub(in crate::application::service) conversation: ConversationId,
}

impl ChatAccessNow for StoredChatAccess {
    fn mode(&self) -> ConversationFuture<'_, ChatAccess> {
        Box::pin(async move {
            let record = load_conversation(self.repository.as_ref(), &self.conversation)
                .await?
                .ok_or(ConversationError::NotFound)?;
            if record.deletion().is_some() {
                return Err(ConversationError::Deleted);
            }
            Ok(chat_access(record.approval_mode()))
        })
    }
}

struct LiveReadReview {
    service: ConversationService,
    stop: watch::Receiver<bool>,
}

#[async_trait]
impl BrowserReadReview for LiveReadReview {
    async fn ask(&self, turn: &BrowserTurn, shown: ReadReviewShown) -> BrowserCardAnswer {
        let Some(live) = self.service.live(&turn.conversation).await else {
            return BrowserCardAnswer::NotShown {
                cause: "conversation_not_running",
            };
        };
        let ask = if shown.tab.is_some() {
            ReviewAsk::BrowserRead
        } else {
            ReviewAsk::BrowserTabs
        };
        let Some(tool) = browser_tool(shown.tool) else {
            return BrowserCardAnswer::NotShown {
                cause: "not_opened",
            };
        };
        let card = match shown.tab {
            Some(tab) => ConversationBrowserAsk {
                tool,
                site: shown.sites.into_iter().next(),
                sites: Vec::new(),
                tab: Some(tab),
                document: None,
                request: None,
                url: None,
                steps: Vec::new(),
                tabs: shown.tabs,
                tabs_omitted: shown.tabs_omitted,
            },
            None => ConversationBrowserAsk {
                tool,
                site: None,
                sites: shown.sites,
                tab: None,
                document: None,
                request: None,
                url: None,
                steps: Vec::new(),
                tabs: shown.tabs,
                tabs_omitted: shown.tabs_omitted,
            },
        };
        ask_browser_card(
            Arc::clone(&live.app_reviews),
            live.app_epoch,
            BrowserCard {
                ask,
                execution: turn.execution.clone(),
                call: turn.call.clone(),
                shown: card,
            },
            self.stop.clone(),
        )
        .await
    }

    fn stopped(&self) -> bool {
        *self.stop.borrow()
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

pub(in crate::application::service) fn chat_access(mode: ConversationApprovalMode) -> ChatAccess {
    match mode {
        ConversationApprovalMode::Ask => ChatAccess::Ask,
        ConversationApprovalMode::Auto => ChatAccess::Auto,
        ConversationApprovalMode::Full => ChatAccess::Full,
    }
}
