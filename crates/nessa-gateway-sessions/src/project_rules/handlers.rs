use async_trait::async_trait;
use nessa_contract_sessions::methods::{ProjectRules, RuleChange};
use nessa_contract_sessions::shapes::{
    ProjectRuleSource, ProjectRulesParams, ProjectRulesResult, RuleChangeAction, RuleChangeParams,
    RuleChangeResult,
};
use nessa_conversation::application::{RuleChangeOp, RuleChangeRequest, StoredRuleSource};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::shapes::ConversationErrorCode;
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

fn source(told: ProjectRuleSource) -> Result<StoredRuleSource, Refused<ConversationErrorCode>> {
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
impl Handle<ProjectRules> for ProjectRulesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ProjectRulesParams,
    ) -> Result<ProjectRulesResult, Refused<ConversationErrorCode>> {
        let asked = RulesAsked {
            project: params.project_id,
            rule: params.rule_id,
            inactive_too: params.include_inactive.unwrap_or(false),
            with_history: params.include_history.unwrap_or(false),
        };
        let read = self.rules.read(this_request(caller), asked).await?;
        let answer = ProjectRulesResult {
            project_id: read.project_id,
            rules: read.rules.into_iter().map(answers::rule).collect(),
            proposals: read.proposals.into_iter().map(answers::proposal).collect(),
            truncated: false,
        };
        fit::rules(caller.frame(), answer).map_err(Refused::Shared)
    }
}

#[async_trait]
impl Handle<RuleChange> for ProjectRulesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: RuleChangeParams,
    ) -> Result<RuleChangeResult, Refused<ConversationErrorCode>> {
        let change = RuleChangeRequest {
            project_id: params.project_id,
            op: op(params.action),
            rule_id: params.rule_id,
            proposal_id: params.proposal_id,
            base_rev: params.base_rev,
            text: params.text,
            source: params.source.map(source).transpose()?,
        };
        let changed = self.rules.change(this_request(caller), change).await?;
        let answer = RuleChangeResult {
            project_id: changed.project_id,
            rule: changed.rule.map(answers::rule),
            proposal: changed.proposal.map(answers::proposal),
            ask_id: changed.ask_id,
            truncated: false,
        };
        fit::change(caller.frame(), answer).map_err(Refused::UnknownShared)
    }
}
