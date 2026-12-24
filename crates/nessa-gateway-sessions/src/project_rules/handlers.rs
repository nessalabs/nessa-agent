use async_trait::async_trait;
use nessa_contract_sessions::methods::{ProjectsChangeRule, ProjectsListRules};
use nessa_contract_sessions::shapes::{
    ProjectRuleSource, ProjectsChangeRuleParams, ProjectsChangeRuleResult, ProjectsListRulesParams,
    ProjectsListRulesResult, RuleChangeAction,
};
use nessa_conversation::application::{RuleChangeOp, RuleChangeRequest, StoredRuleSource};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::shapes::SessionErrorCode;
use nessa_product_values::SharedRefusal;

use super::{answers, fit, ProjectRulesArea, RulesAsked};
use crate::door::this_request;

fn op(action: RuleChangeAction) -> RuleChangeOp {
    match action {
        RuleChangeAction::Propose => RuleChangeOp::Propose,
        RuleChangeAction::Confirm => RuleChangeOp::Confirm,
        RuleChangeAction::Reject => RuleChangeOp::Reject,
        RuleChangeAction::Edit => RuleChangeOp::Edit,
        RuleChangeAction::Retire => RuleChangeOp::Retire,
        RuleChangeAction::Decline => RuleChangeOp::Decline,
        RuleChangeAction::AskQuestion => RuleChangeOp::AskQuestion,
    }
}

fn source(told: ProjectRuleSource) -> Result<StoredRuleSource, Refused<SessionErrorCode>> {
    let assumption = told.assumption.map(u8::try_from).transpose();
    Ok(StoredRuleSource {
        kind: told.kind,
        label: told.label,
        ask_id: told.ask_id,
        assumption: assumption.map_err(|_| Refused::Shared(SharedRefusal::InvalidRequest))?,
        vision_url: told.vision_url,
        content_hash: told.content_hash,
    })
}

#[async_trait]
impl Handle<ProjectsListRules> for ProjectRulesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ProjectsListRulesParams,
    ) -> Result<ProjectsListRulesResult, Refused<SessionErrorCode>> {
        let asked = RulesAsked {
            project: params.project_id,
            rule: params.rule_id,
            inactive_too: params.include_inactive.unwrap_or(false),
            with_history: params.include_history.unwrap_or(false),
        };
        let read = self.rules.read(this_request(caller), asked).await?;
        let answer = ProjectsListRulesResult {
            project_id: read.project_id,
            items: read.rules.into_iter().map(answers::rule).collect(),
            proposals: read.proposals.into_iter().map(answers::proposal).collect(),
            truncated: false,
        };
        fit::rules(caller.frame(), answer).map_err(Refused::Shared)
    }
}

#[async_trait]
impl Handle<ProjectsChangeRule> for ProjectRulesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ProjectsChangeRuleParams,
    ) -> Result<ProjectsChangeRuleResult, Refused<SessionErrorCode>> {
        let change = RuleChangeRequest {
            project_id: params.project_id,
            op: op(params.action),
            rule_id: params.rule_id,
            proposal_id: params.proposal_id,
            base_rev: params.if_revision,
            text: params.text,
            source: params.source.map(source).transpose()?,
        };
        let changed = self.rules.change(this_request(caller), change).await?;
        let answer = ProjectsChangeRuleResult {
            project_id: changed.project_id,
            rule: changed.rule.map(answers::rule),
            proposal: changed.proposal.map(answers::proposal),
            ask_id: changed.ask_id,
            truncated: false,
        };
        fit::change(caller.frame(), answer).map_err(Refused::UnknownShared)
    }
}
