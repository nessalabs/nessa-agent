use nessa_auth_ports::domain::OwnerRef;
use nessa_auth_ports::domain::PrincipalId;
use nessa_types::agents::accounts::AgentAccountId;
use nessa_types::agents::{AccountKind, AgentId};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountUseFacts {
    pub account: AgentAccountId,
    pub agent: AgentId,
    pub kind: AccountKind,
    pub account_owner: Option<PrincipalId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccountUseDecision {
    Allow,
    Deny { policy_ids: Vec<String> },
}

pub trait AgentAccountPolicyEvaluator: Send + Sync {
    fn may_use(&self, chat_owner: &OwnerRef, facts: &AccountUseFacts) -> AccountUseDecision;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountManagement {
    Add,
    See,
    Rename,
    Choose,
    SignIn,
    Remove,
}

impl AccountManagement {
    pub fn name(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::See => "see",
            Self::Rename => "rename",
            Self::Choose => "choose",
            Self::SignIn => "signIn",
            Self::Remove => "remove",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountCaller {
    pub principal: PrincipalId,
    pub role: String,
    pub active: bool,
    pub surface: String,
}

pub trait AgentAccountManagementPolicyEvaluator: Send + Sync {
    fn may_manage(
        &self,
        caller: &AccountCaller,
        what: AccountManagement,
        facts: &AccountUseFacts,
    ) -> AccountUseDecision;
}
