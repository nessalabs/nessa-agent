use async_trait::async_trait;
use nessa_contract_sessions::methods::{PermissionRulesList, PermissionRulesRevoke};
use nessa_contract_sessions::shapes::{
    PermissionRule, PermissionRuleEffect, PermissionRuleReach, PermissionRulesListParams,
    PermissionRulesListResult, PermissionRulesRevokeParams, PermissionRulesRevokeResult,
};
use nessa_conversation::application::ListedPermissionRule;
use nessa_conversation::domain::RuleReach;
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::shapes::SessionErrorCode;
use nessa_product_values::SharedRefusal;
use nessa_product_values::UnlistedCode;

use super::{PermissionRulesArea, RulesFailed};
use crate::door::themselves;

fn refused(failed: RulesFailed, unavailable: Refused<UnlistedCode>) -> Refused<UnlistedCode> {
    match failed {
        RulesFailed::InvalidRequest => Refused::Shared(SharedRefusal::InvalidRequest),
        RulesFailed::NotAllowed => Refused::Shared(SharedRefusal::NotAllowed),
        RulesFailed::NotConfigured => {
            Refused::Because(UnlistedCode(SessionErrorCode::NotSupported.as_str()))
        }
        RulesFailed::Unavailable => unavailable,
    }
}

fn listed(rule: ListedPermissionRule) -> Option<PermissionRule> {
    let effect = match rule.effect {
        "allow" => PermissionRuleEffect::Allow,
        "deny" => PermissionRuleEffect::Deny,
        _ => return None,
    };
    let reach = match rule.reach {
        RuleReach::Tool => PermissionRuleReach::Tool,
        RuleReach::Command(_) => PermissionRuleReach::Command,
        RuleReach::Reading(_) => PermissionRuleReach::Reading,
        RuleReach::Changes(_) => PermissionRuleReach::Changes,
        RuleReach::Site(_) => PermissionRuleReach::Site,
    };
    let target = Some(rule.reach.target())
        .filter(|target| !target.is_empty())
        .map(str::to_owned);
    Some(PermissionRule {
        rule_id: rule.id,
        revision: rule.revision,
        workspace: rule.workspace,
        source: rule.source,
        tool: rule.tool,
        reach,
        target,
        effect,
    })
}

#[async_trait]
impl Handle<PermissionRulesList> for PermissionRulesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PermissionRulesListParams,
    ) -> Result<PermissionRulesListResult, Refused<UnlistedCode>> {
        let standing = self.standings.of(caller).await.map_err(Refused::Shared)?;
        match self.rules.list(standing) {
            Ok(rules) => Ok(PermissionRulesListResult {
                request_id: params.request_id,
                items: rules.into_iter().filter_map(listed).collect(),
            }),
            Err(failed) => Err(refused(failed, Refused::Shared(SharedRefusal::Unavailable))),
        }
    }
}

#[async_trait]
impl Handle<PermissionRulesRevoke> for PermissionRulesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PermissionRulesRevokeParams,
    ) -> Result<PermissionRulesRevokeResult, Refused<UnlistedCode>> {
        let standing = self.standings.of(caller).await.map_err(Refused::Shared)?;
        let by = themselves(caller, params.request_id.clone());
        match self.rules.revoke(&params.rule_id, standing, &by) {
            Ok(applied) => Ok(PermissionRulesRevokeResult {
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
