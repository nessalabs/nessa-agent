//! Whether a chat's owner may run it on an agent account: a policy question,
//! so Cedar answers it (CODING_STANDARDS.md, "Policy goes through Cedar").
//!
//! ```text
//! account_for(owner, agent, requested) ──facts──▶ AgentAccountPolicyEvaluator ──▶ allow | deny(policy ids)
//! ```
//!
//! Rust hands over facts only: who owns the chat, who owns the account (none
//! for `default`), and the account's agent and kind. The adapter lives in a
//! `cedar` directory and holds the policies; it arrives with `account_for`.

use nessa_auth::domain::OwnerRef;
use nessa_auth::domain::PrincipalId;
use nessa_types::agents::accounts::AgentAccountId;
use nessa_types::agents::{AccountKind, AgentId};

/// The facts about one account Cedar decides on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountUseFacts {
    pub account: AgentAccountId,
    pub agent: AgentId,
    pub kind: AccountKind,
    /// The person who added it; none for `default`.
    pub account_owner: Option<PrincipalId>,
}

/// Cedar's answer, with the policies that decided it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccountUseDecision {
    Allow,
    Deny { policy_ids: Vec<String> },
}

/// May a chat owned by `chat_owner` run on the account `facts` describe?
pub trait AgentAccountPolicyEvaluator: Send + Sync {
    fn may_use(&self, chat_owner: &OwnerRef, facts: &AccountUseFacts) -> AccountUseDecision;
}
