use async_trait::async_trait;
use nessa_contract_sessions::methods::{
    ConversationPermissionRules, ConversationRevokePermissionRule,
};
use nessa_contract_sessions::shapes::{
    ConversationPermissionRulesParams, ConversationPermissionRulesResult,
    ConversationRevokePermissionRuleParams, ConversationRevokePermissionRuleResult, PermissionRule,
    PermissionRuleEffect,
};
use nessa_conversation::application::{ListedPermissionRule, RulePrincipal};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::shapes::ConversationErrorCode;
use nessa_product_values::SharedRefusal;
use nessa_product_values::UnlistedCode;

use super::{PermissionRulesArea, RulesFailed};
use crate::door::themselves;

impl PermissionRulesArea {
    async fn standing(&self, caller: &Caller) -> Result<RulePrincipal, SharedRefusal> {
        RulePrincipal::current(self.access.as_ref(), self.clock.as_ref(), caller.session())
            .await
            .map_err(|error| {
                if error.is_momentary() {
                    SharedRefusal::Unavailable
                } else {
                    SharedRefusal::NotSignedIn
                }
            })
    }
}

fn refused(failed: RulesFailed, unavailable: Refused<UnlistedCode>) -> Refused<UnlistedCode> {
    match failed {
        RulesFailed::InvalidRequest => Refused::Shared(SharedRefusal::InvalidRequest),
        RulesFailed::NotAllowed => Refused::Shared(SharedRefusal::NotAllowed),
        RulesFailed::NotConfigured => Refused::Because(UnlistedCode(
            ConversationErrorCode::ConversationsNotConfigured.as_str(),
        )),
        RulesFailed::Unavailable => unavailable,
    }
}

fn listed(rule: ListedPermissionRule) -> Option<PermissionRule> {
    let effect = match rule.effect {
        "allow" => PermissionRuleEffect::Allow,
        "deny" => PermissionRuleEffect::Deny,
        _ => return None,
    };
    Some(PermissionRule {
        id: rule.id,
        revision: rule.revision,
        workspace: rule.workspace,
        source: rule.source,
        tool: rule.tool,
        site: rule.site,
        effect,
    })
}

#[async_trait]
impl Handle<ConversationPermissionRules> for PermissionRulesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationPermissionRulesParams,
    ) -> Result<ConversationPermissionRulesResult, Refused<UnlistedCode>> {
        let standing = self.standing(caller).await.map_err(Refused::Shared)?;
        match self.rules.list(standing) {
            Ok(rules) => Ok(ConversationPermissionRulesResult {
                request_id: params.request_id,
                rules: rules.into_iter().filter_map(listed).collect(),
            }),
            Err(failed) => Err(refused(failed, Refused::Shared(SharedRefusal::Unavailable))),
        }
    }
}

#[async_trait]
impl Handle<ConversationRevokePermissionRule> for PermissionRulesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationRevokePermissionRuleParams,
    ) -> Result<ConversationRevokePermissionRuleResult, Refused<UnlistedCode>> {
        let standing = self.standing(caller).await.map_err(Refused::Shared)?;
        let by = themselves(caller, params.request_id.clone());
        match self.rules.revoke(&params.rule_id, standing, &by) {
            Ok(applied) => Ok(ConversationRevokePermissionRuleResult {
                request_id: params.request_id,
                applied,
            }),
            Err(failed) => Err(refused(
                failed,
                Refused::UnknownShared(SharedRefusal::Unavailable),
            )),
        }
    }
}
