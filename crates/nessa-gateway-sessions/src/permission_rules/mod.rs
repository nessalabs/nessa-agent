mod handlers;

use std::sync::Arc;

use nessa_contract_sessions::methods::{
    ConversationPermissionRules, ConversationRevokePermissionRule,
};
use nessa_conversation::application::{ConversationCaller, ListedPermissionRule, RulePrincipal};
use nessa_gateway_frame::Routes;

use crate::standings::Standings;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RulesFailed {
    InvalidRequest,
    NotAllowed,
    NotConfigured,
    Unavailable,
}

pub trait KeptRules: Send + Sync {
    fn may_remember(&self, standing: RulePrincipal) -> Result<(), RulesFailed>;

    fn list(&self, standing: RulePrincipal) -> Result<Vec<ListedPermissionRule>, RulesFailed>;

    fn revoke(
        &self,
        id: &str,
        standing: RulePrincipal,
        by: &ConversationCaller,
    ) -> Result<bool, RulesFailed>;
}

pub struct PermissionRulesArea {
    pub standings: Standings,
    pub rules: Arc<dyn KeptRules>,
}

impl PermissionRulesArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<ConversationPermissionRules, _>(&area)
            .on::<ConversationRevokePermissionRule, _>(&area)
    }
}
