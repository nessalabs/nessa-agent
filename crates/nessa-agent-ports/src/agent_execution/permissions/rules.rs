//! Scoped permission rules and the notices a waiting review raises.
//!
//! A rule answers a later review of one tool in one workspace. The host
//! stores it and decides it; these types do not. A notice names a review
//! that is still waiting, and is cleared when that review is answered,
//! cancelled, or settled by its deadline.
//!
//! The rule and its audit record commit together in the host store. A later
//! failure to record the permission answer does not remove the rule.
//!
//! ```text
//! owner turn ──arm──▶ PermissionRules::offers_remember
//! review ──settle──▶ live rule selects the once option (Rule basis)
//! review left pending ──waiting──▶ ReviewNotices
//! answer | cancel | deadline ──clear──▶ ReviewNotices
//! ```

use crate::agent_execution::permissions::{ActionContext, ApprovalRuleReference};
use crate::agent_execution::providers::ApprovalMode;
use nessa_agent_domain::agent_execution::executions::ExecutionId;
use nessa_agent_domain::agent_execution::permissions::{
    PermissionEffect, PermissionId, PermissionOption, PermissionScope,
};
use nessa_agent_domain::agent_execution::tools::McpTool;

/// Option id of Nessa's "always allow in this project" choice.
pub const REMEMBER_ALLOW: &str = "nessa.remember.allow";
/// Option id of Nessa's "always deny in this project" choice.
pub const REMEMBER_DENY: &str = "nessa.remember.deny";

/// Whether `id` is one of Nessa's remember choices.
pub fn is_remember_option(id: &str) -> bool {
    id == REMEMBER_ALLOW || id == REMEMBER_DENY
}

/// The answer of `effect` that holds for this request alone, whatever order the
/// agent lists its choices in: neither one that the agent program keeps by itself
/// nor one that Nessa remembers.
pub fn once_option(
    choices: &[PermissionOption],
    effect: PermissionEffect,
) -> Option<&PermissionOption> {
    choices.iter().find(|option| {
        let decision = option.decision();
        decision.effect() == effect
            && decision.scope() == &PermissionScope::request()
            && !option.kept_by_harness()
            && !is_remember_option(option.id().as_str())
    })
}

/// The effect a remember option stores. `None` when `id` is not one.
pub fn remember_effect(id: &str) -> Option<PermissionEffect> {
    match id {
        REMEMBER_ALLOW => Some(PermissionEffect::Allow),
        REMEMBER_DENY => Some(PermissionEffect::Deny),
        _ => None,
    }
}

/// A live rule that can answer a review, and the effect it selects.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettledRule {
    reference: ApprovalRuleReference,
    effect: PermissionEffect,
}

impl SettledRule {
    /// A rule the host has already stored. Construction does not store one.
    pub fn new(reference: ApprovalRuleReference, effect: PermissionEffect) -> Self {
        Self { reference, effect }
    }

    /// The rule, its revision, and who granted it.
    pub fn reference(&self) -> &ApprovalRuleReference {
        &self.reference
    }

    /// Allow or deny. The review is answered with the once option of this effect.
    pub fn effect(&self) -> PermissionEffect {
        self.effect
    }
}

/// Who is answering, as the host verified it.
///
/// Cedar is asked as this caller. A missing caller is not treated as the owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PermissionCaller {
    /// The conversation's owner.
    Owner,
    /// Someone holding a share grant.
    Grant,
}

/// What remembering a choice asks the host to store.
#[derive(Clone, Debug)]
pub struct RememberRequest<'a> {
    /// Absolute workspace path the rule is scoped to.
    pub workspace: &'a str,
    /// Harness source: `claude` or `codex`.
    pub source: &'a str,
    /// Tool name the review named.
    pub tool: &'a str,
    /// Site host the rule is scoped to. Absent when the rule is not for one site.
    pub site: Option<&'a str>,
    /// Allow or deny.
    pub effect: PermissionEffect,
    /// The person who clicked. The rule records this grantor.
    pub granted_by: &'a ActionContext,
    /// Who is asking to store the rule. The host verified this.
    pub caller: PermissionCaller,
    /// The conversation this execution belongs to. The same execution id in
    /// another conversation is a different turn.
    pub conversation_id: &'a str,
    /// The execution whose review offered the choice.
    pub execution_id: &'a ExecutionId,
}

/// Why a remember choice was not stored. The review stays pending.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RememberError {
    /// The caller may not create a rule, or the turn was not the owner's.
    Refused,
    /// The store or the policy could not be asked. Nothing was written.
    Unavailable,
}

/// A review's tool, as the agent announced it, on an MCP server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewedMcpCall {
    /// The name the review shows, which is what a person's rule is about.
    pub name: String,
    /// The server, one the session was opened with, and the tool on it.
    pub tool: McpTool,
    /// The arguments the review carries.
    pub arguments_json: String,
}

/// Host store of scoped permission rules.
///
/// `settle` returns a live rule or nothing. Nothing means ask the person.
/// A failure to read the store is nothing, so a broken store never allows
/// or denies a tool by itself. `remember` is the opposite: a failure leaves
/// the review pending and writes nothing. `caller` is the turn's principal.
/// A host does not rewrite a grant as the owner.
pub trait PermissionRules: Send + Sync {
    /// A live rule for this tool in this workspace, asked as `caller`, if one
    /// should answer it. `site` is the host when the review names one.
    /// `caller` is the turn's principal. A host does not rewrite a grant as
    /// the owner.
    fn settle(
        &self,
        caller: PermissionCaller,
        workspace: &str,
        source: &str,
        tool: &str,
        site: Option<&str>,
    ) -> Option<SettledRule>;

    /// Nessa's own rule for an agent reading the history of the chat it runs
    /// in, when `call` is such a read. It never allows a call that a person's
    /// rule denies. The default is a host without that rule.
    fn settle_own_history(
        &self,
        _caller: PermissionCaller,
        _workspace: &str,
        _source: &str,
        _call: &ReviewedMcpCall,
    ) -> Option<SettledRule> {
        None
    }

    /// Whether the access `preset` a session runs in allows its reviews with
    /// no person asked, for a turn of `caller`. It is asked only when no rule
    /// answered. The default is a host whose presets allow nothing by
    /// themselves.
    fn preset_allows(&self, _caller: PermissionCaller, _preset: ApprovalMode) -> bool {
        false
    }

    /// Whether this execution in `conversation_id` may be offered Nessa's
    /// remember choices. The same execution id in another conversation is not.
    fn offers_remember(&self, conversation_id: &str, execution: &ExecutionId) -> bool;

    /// Record whether `execution` in `conversation_id` may be offered
    /// remember choices.
    ///
    /// `owner` is that offer. An owner turn whose membership cannot use a
    /// remember choice is recorded as not offered. A later arm of another
    /// conversation does not replace this one.
    fn arm(&self, conversation_id: &str, execution: &ExecutionId, owner: bool);

    /// Record that the answer identified by `conversation`, `execution`, and
    /// `request_id` is `caller`. The host sets this before that answer is
    /// queued. A later note for the same key replaces this one. Reading it in
    /// [`Self::answerer`] removes it, so a later answer is not attributed to
    /// an earlier caller. The same execution id in another conversation is a
    /// different answer.
    fn note_answerer(
        &self,
        conversation: &str,
        execution: &ExecutionId,
        request_id: &str,
        caller: PermissionCaller,
    ) {
        let _ = (self, conversation, execution, request_id, caller);
    }

    /// The caller noted for this answer, if the host set one.
    ///
    /// `None` when it did not. Callers must not treat `None` as the owner.
    /// Reading removes the note.
    fn answerer(
        &self,
        conversation: &str,
        execution: &ExecutionId,
        request_id: &str,
    ) -> Option<PermissionCaller> {
        let _ = (self, conversation, execution, request_id);
        None
    }

    /// Store a rule for `request.caller`. The review stays pending on error.
    /// Cedar admits or refuses that caller; the owner is not assumed.
    ///
    /// The rule and its audit record commit together. A failure writes
    /// neither. A later failure to record the permission answer does not
    /// remove the rule: the grant was already recorded.
    fn remember(&self, request: RememberRequest<'_>) -> Result<SettledRule, RememberError>;
}

/// No rules, and no execution is offered a remember choice.
#[derive(Clone, Copy, Debug, Default)]
pub struct IdlePermissionRules;

impl PermissionRules for IdlePermissionRules {
    fn settle(
        &self,
        _: PermissionCaller,
        _: &str,
        _: &str,
        _: &str,
        _: Option<&str>,
    ) -> Option<SettledRule> {
        None
    }
    fn offers_remember(&self, _: &str, _: &ExecutionId) -> bool {
        false
    }
    fn arm(&self, _: &str, _: &ExecutionId, _: bool) {}
    fn remember(&self, _: RememberRequest<'_>) -> Result<SettledRule, RememberError> {
        Err(RememberError::Refused)
    }
}

/// A review that is waiting on a person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewNotice {
    /// Conversation the review belongs to. The SDK session key is that id.
    pub conversation_id: String,
    /// Execution that owns the review.
    pub execution_id: ExecutionId,
    /// Pending permission identity.
    pub permission_id: PermissionId,
    /// Tool the review named.
    pub tool: String,
}

/// Notices a waiting review raises, and clears when the review ends.
pub trait ReviewNotices: Send + Sync {
    /// `notice` is waiting. A second call for the same review replaces it.
    ///
    /// The same execution and permission ids in another conversation are a
    /// different review. `permissionId` is only unique within one execution,
    /// and two conversations can use the same execution id.
    fn waiting(&self, notice: &ReviewNotice);
    /// The review was answered, cancelled, or settled by its deadline.
    ///
    /// `conversation` is part of the identity, with the execution and the
    /// permission. Clearing one conversation leaves another conversation's
    /// review that happens to reuse those ids.
    fn clear(&self, conversation: &str, execution: &ExecutionId, permission: &PermissionId);
}

/// No notices.
#[derive(Clone, Copy, Debug, Default)]
pub struct IdleReviewNotices;

impl ReviewNotices for IdleReviewNotices {
    fn waiting(&self, _: &ReviewNotice) {}
    fn clear(&self, _: &str, _: &ExecutionId, _: &PermissionId) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_agent_domain::agent_execution::permissions::{
        PermissionApplicationId, PermissionDecision, PermissionOptionId,
    };

    fn option(id: &str, scope: PermissionScope) -> PermissionOption {
        let decision = PermissionDecision::new(PermissionEffect::Allow, scope);
        PermissionOption::new(PermissionOptionId::new(id).unwrap(), id, decision).unwrap()
    }

    #[test]
    fn spec_embed_022_once_is_only_this_request() {
        let application = PermissionApplicationId::new("app").unwrap();
        let mut choices = vec![
            option("everywhere", PermissionScope::application(application)),
            option("always", PermissionScope::request()).kept_by_the_harness(),
            option(REMEMBER_ALLOW, PermissionScope::request()),
        ];
        assert_eq!(once_option(&choices, PermissionEffect::Allow), None);
        choices.push(option("once", PermissionScope::request()));
        let once = once_option(&choices, PermissionEffect::Allow).unwrap();
        assert_eq!(once.id().as_str(), "once");
        assert_eq!(once_option(&choices, PermissionEffect::Deny), None);
    }
}
