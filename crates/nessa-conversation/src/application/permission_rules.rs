use async_trait::async_trait;
use nessa_agent_domain::agent_execution::permissions::PermissionEffect;
use nessa_agent_ports::agent_execution::permissions::{ActionContext, PermissionCaller};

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
pub struct RuleSubject<'a> {
    pub tool: &'a str,
    pub site: Option<&'a str>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredPermissionRule {
    pub id: String,
    pub revision: String,
    pub workspace: String,
    pub source: String,
    pub tool: String,
    pub site: Option<String>,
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

pub trait PermissionRulePolicyEvaluator: Send + Sync {
    fn settle(
        &self,
        principal: RulePrincipal,
        workspace: &str,
        source: &str,
        tool: &str,
        site: Option<&str>,
        rules: &[StoredPermissionRule],
    ) -> Result<RuleSettlement, PermissionRuleUnavailable>;

    fn may(
        &self,
        principal: RulePrincipal,
        change: RuleChange,
        grant: Option<RuleSubject<'_>>,
    ) -> Result<bool, PermissionRuleUnavailable>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedPermissionRule {
    pub id: String,
    pub revision: String,
    pub workspace: String,
    pub source: String,
    pub tool: String,
    pub site: Option<String>,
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
