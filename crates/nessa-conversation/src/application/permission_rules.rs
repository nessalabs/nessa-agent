use super::call_reach::call_reach;
use crate::domain::{CallReach, RuleReach, Site};
use async_trait::async_trait;
use nessa_agent_domain::agent_execution::permissions::{
    PermissionEffect, RuleSubject, TurnStanding,
};
use nessa_agent_ports::agent_execution::permissions::{ActionContext, PermissionCaller};

use nessa_agent_ports::agent_execution::providers::ApprovalMode;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RulePrincipal {
    Owner,
    Grant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleChange {
    Grant,
    Revoke,
    List,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuleDraft<'a> {
    pub tool: &'a str,
    pub reach: &'a RuleReach,
    pub effect: PermissionEffect,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskedCall<'a> {
    pub tool: &'a str,
    pub reach: CallReach,
}

impl<'a> AskedCall<'a> {
    pub fn of(about: RuleSubject<'a>, workspace: &str) -> Option<Self> {
        let (tool, reach) = match about {
            RuleSubject::Call(call) => (call.name.as_str(), call_reach(call, workspace)),
            RuleSubject::Site { tool, site } => (tool, CallReach::on_site(&Site::parse(site)?)),
        };
        (!tool.is_empty()).then_some(Self { tool, reach })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredPermissionRule {
    pub id: String,
    pub revision: String,
    pub workspace: String,
    pub source: String,
    pub tool: String,
    pub reach: RuleReach,
    pub effect: PermissionEffect,
    pub granted_by: ActionContext,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RuleSettlement {
    Ask,
    Allow { rule_id: String },
    Deny { rule_id: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PermissionRuleUnavailable;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnCall<'a> {
    pub server: &'a str,
    pub tool: &'a str,
    pub arguments: Option<BTreeSet<String>>,
}

impl<'a> OwnCall<'a> {
    pub fn of(server: &'a str, tool: &'a str, arguments_json: &str) -> Self {
        let arguments =
            serde_json::from_str::<BTreeMap<String, serde::de::IgnoredAny>>(arguments_json)
                .ok()
                .map(|call| call.into_keys().collect());
        Self {
            server,
            tool,
            arguments,
        }
    }
}

pub trait PermissionRulePolicyEvaluator: Send + Sync {
    fn own_call_rule(
        &self,
        standing: TurnStanding,
        call: &OwnCall<'_>,
    ) -> Result<Option<String>, PermissionRuleUnavailable>;

    fn may_act_without_review(
        &self,
        principal: RulePrincipal,
        preset: ApprovalMode,
    ) -> Result<bool, PermissionRuleUnavailable>;

    fn settle(
        &self,
        principal: RulePrincipal,
        workspace: &str,
        source: &str,
        call: &AskedCall<'_>,
        rules: &[StoredPermissionRule],
    ) -> Result<RuleSettlement, PermissionRuleUnavailable>;

    fn may(
        &self,
        principal: RulePrincipal,
        change: RuleChange,
        grant: Option<RuleDraft<'_>>,
    ) -> Result<bool, PermissionRuleUnavailable>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedPermissionRule {
    pub id: String,
    pub revision: String,
    pub workspace: String,
    pub source: String,
    pub tool: String,
    pub reach: RuleReach,
    pub effect: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleCatalogError {
    Refused,
    Unavailable,
}

pub fn rule_principal(caller: PermissionCaller) -> RulePrincipal {
    match caller {
        PermissionCaller::Owner => RulePrincipal::Owner,
        PermissionCaller::Grant => RulePrincipal::Grant,
    }
}

pub fn standing_principal(standing: TurnStanding) -> RulePrincipal {
    if standing.is_owner() {
        RulePrincipal::Owner
    } else {
        RulePrincipal::Grant
    }
}

pub trait PermissionRuleCatalog: Send + Sync {
    fn authorize(
        &self,
        principal: RulePrincipal,
        change: RuleChange,
    ) -> Result<(), RuleCatalogError>;
    fn list(&self, principal: RulePrincipal)
        -> Result<Vec<ListedPermissionRule>, RuleCatalogError>;
    fn revoke(
        &self,
        id: &str,
        principal: RulePrincipal,
        actor: &ActionContext,
    ) -> Result<bool, RuleCatalogError>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublishedReview {
    pub conversation_id: String,
    pub execution_id: String,
    pub permission_id: String,
    pub tool: String,
}

#[async_trait]
pub trait ReviewBoard: Send + Sync {
    fn current(&self) -> (u64, Vec<PublishedReview>);
    fn is_current(&self, generation: u64, visibility: u64) -> bool;
    async fn wait_after(&self, seen: u64);
    fn visibility(&self) -> u64;
    fn recheck_visibility(&self);
    async fn wait_for_visibility(&self, seen: u64);
}

pub trait RememberedRules: PermissionRuleCatalog + ReviewBoard {}

impl<M: PermissionRuleCatalog + ReviewBoard> RememberedRules for M {}

pub const MAX_WAITING_REVIEWS: usize = 128;
