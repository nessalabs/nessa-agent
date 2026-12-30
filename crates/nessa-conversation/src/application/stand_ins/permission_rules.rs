use std::sync::{Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use nessa_agent_domain::agent_execution::executions::ExecutionId;
use nessa_agent_domain::agent_execution::permissions::PermissionId;
use nessa_agent_ports::agent_execution::permissions::{ActionContext, ReviewNotice, ReviewNotices};
use tokio::sync::Notify;

use crate::application::{
    ListedPermissionRule, PermissionRuleCatalog, PublishedReview, ReviewBoard, RuleCatalogError,
    RuleChange, RulePrincipal, MAX_WAITING_REVIEWS,
};

#[derive(Default)]
struct Held {
    rules: Vec<ListedPermissionRule>,
    fault: Option<RuleCatalogError>,
    revoked_by: Vec<ActionContext>,
    reviews: Vec<PublishedReview>,
    generation: u64,
    visibility: u64,
}

#[derive(Default)]
pub struct StandInPermissionRules {
    held: Mutex<Held>,
    moved: Notify,
}

impl StandInPermissionRules {
    pub fn holding(rules: Vec<ListedPermissionRule>) -> Self {
        Self {
            held: Mutex::new(Held {
                rules,
                ..Held::default()
            }),
            moved: Notify::new(),
        }
    }

    pub fn rule(id: &str, source: &str) -> ListedPermissionRule {
        ListedPermissionRule {
            id: id.to_owned(),
            revision: "1".to_owned(),
            workspace: "/work".to_owned(),
            source: source.to_owned(),
            tool: "Bash".to_owned(),
            reach: crate::domain::RuleReach::Tool,
            effect: "allow",
        }
    }

    pub fn break_catalog(&self, fault: RuleCatalogError) {
        self.held().fault = Some(fault);
    }

    pub fn mend_catalog(&self) {
        self.held().fault = None;
    }

    pub fn revoked_by(&self) -> Vec<ActionContext> {
        self.held().revoked_by.clone()
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn admitted(&self, principal: RulePrincipal) -> Result<MutexGuard<'_, Held>, RuleCatalogError> {
        let held = self.held();
        match (held.fault, principal) {
            (Some(fault), _) => Err(fault),
            (None, RulePrincipal::Grant) => Err(RuleCatalogError::Refused),
            (None, RulePrincipal::Owner) => Ok(held),
        }
    }

    fn change_reviews(&self, change: impl FnOnce(&mut Vec<PublishedReview>)) {
        let mut held = self.held();
        let before = held.reviews.clone();
        change(&mut held.reviews);
        if held.reviews != before {
            held.generation += 1;
            drop(held);
            self.moved.notify_waiters();
        }
    }

    async fn wait_until(&self, moved: impl Fn(&Held) -> bool) {
        loop {
            let notified = self.moved.notified();
            if moved(&self.held()) {
                return;
            }
            notified.await;
        }
    }
}

impl PermissionRuleCatalog for StandInPermissionRules {
    fn authorize(
        &self,
        principal: RulePrincipal,
        _change: RuleChange,
    ) -> Result<(), RuleCatalogError> {
        self.admitted(principal).map(drop)
    }

    fn list(
        &self,
        principal: RulePrincipal,
    ) -> Result<Vec<ListedPermissionRule>, RuleCatalogError> {
        Ok(self.admitted(principal)?.rules.clone())
    }

    fn revoke(
        &self,
        id: &str,
        principal: RulePrincipal,
        actor: &ActionContext,
    ) -> Result<bool, RuleCatalogError> {
        let mut held = self.admitted(principal)?;
        let before = held.rules.len();
        held.rules.retain(|rule| rule.id != id);
        let revoked = held.rules.len() != before;
        if revoked {
            held.revoked_by.push(actor.clone());
        }
        Ok(revoked)
    }
}

impl ReviewNotices for StandInPermissionRules {
    fn waiting(&self, notice: &ReviewNotice) {
        self.change_reviews(|reviews| {
            let published = PublishedReview {
                conversation_id: notice.conversation_id.clone(),
                execution_id: notice.execution_id.as_str().to_owned(),
                permission_id: notice.permission_id.as_str().to_owned(),
                tool: notice.tool.clone(),
            };
            let place = reviews.iter().position(|review| {
                review.conversation_id == published.conversation_id
                    && review.execution_id == published.execution_id
                    && review.permission_id == published.permission_id
            });
            match place {
                Some(place) => reviews[place] = published,
                None => reviews.push(published),
            }
            if reviews.len() > MAX_WAITING_REVIEWS {
                reviews.remove(0);
            }
        });
    }

    fn clear(&self, conversation: &str, execution: &ExecutionId, permission: &PermissionId) {
        self.change_reviews(|reviews| {
            reviews.retain(|review| {
                review.conversation_id != conversation
                    || review.execution_id != execution.as_str()
                    || review.permission_id != permission.as_str()
            });
        });
    }
}

#[async_trait]
impl ReviewBoard for StandInPermissionRules {
    fn current(&self) -> (u64, Vec<PublishedReview>) {
        let held = self.held();
        (held.generation, held.reviews.clone())
    }

    fn is_current(&self, generation: u64, visibility: u64) -> bool {
        let held = self.held();
        generation != u64::MAX
            && visibility != u64::MAX
            && held.generation == generation
            && held.visibility == visibility
    }

    async fn wait_after(&self, seen: u64) {
        self.wait_until(|held| held.generation != seen).await;
    }

    fn visibility(&self) -> u64 {
        self.held().visibility
    }

    fn recheck_visibility(&self) {
        self.held().visibility += 1;
        self.moved.notify_waiters();
    }

    async fn wait_for_visibility(&self, seen: u64) {
        self.wait_until(|held| held.visibility != seen).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::contract_tests::{
        permission_rule_catalog_contract, review_board_contract,
    };

    #[test]
    fn the_stand_in_keeps_the_review_board_contract() {
        review_board_contract(&StandInPermissionRules::default());
    }

    #[test]
    fn a_spent_version_never_matches() {
        for (generation, visibility) in [(u64::MAX, 0), (0, u64::MAX)] {
            let rules = StandInPermissionRules::default();
            rules.held().generation = generation;
            rules.held().visibility = visibility;
            assert!(!rules.is_current(generation, visibility));
        }
    }

    #[test]
    fn the_stand_in_keeps_the_rule_catalog_contract() {
        let stored = ["first", "second", "third"];
        let rules = StandInPermissionRules::holding(
            stored
                .map(|id| StandInPermissionRules::rule(id, "claude"))
                .to_vec(),
        );
        permission_rule_catalog_contract(&rules, stored);
    }
}
