use std::sync::Arc;

use nessa_conversation::application::{
    ConversationCaller, ListedPermissionRule, PermissionRuleCatalog, RuleCatalogError,
    RulePrincipal,
};

use crate::permission_rules::{KeptRules, RulesFailed};

pub struct CatalogRules(pub Arc<dyn PermissionRuleCatalog>);

fn failed(error: RuleCatalogError) -> RulesFailed {
    match error {
        RuleCatalogError::Refused => RulesFailed::NotAllowed,
        RuleCatalogError::Unavailable => RulesFailed::Unavailable,
    }
}

impl KeptRules for CatalogRules {
    fn list(&self, standing: RulePrincipal) -> Result<Vec<ListedPermissionRule>, RulesFailed> {
        self.0.list(standing).map_err(failed)
    }

    fn revoke(
        &self,
        id: &str,
        standing: RulePrincipal,
        by: &ConversationCaller,
    ) -> Result<bool, RulesFailed> {
        let by = by.actor().map_err(|_| RulesFailed::InvalidRequest)?;
        self.0.revoke(id, standing, &by).map_err(failed)
    }
}
