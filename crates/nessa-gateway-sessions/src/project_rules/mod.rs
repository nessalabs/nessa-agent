pub(crate) mod answers;
mod fit;
mod handlers;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_conversation::application::{
    ConversationCaller, ProjectRulesRead, RuleChangeOutcome, RuleChangeRequest,
};
use nessa_gateway_frame::Routes;

use crate::failed::Failed;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RulesAsked {
    pub project: String,
    pub rule: Option<String>,
    pub inactive_too: bool,
    pub with_history: bool,
}

#[async_trait]
pub trait RulesOfProjects: Send + Sync {
    async fn read(
        &self,
        by: ConversationCaller,
        asked: RulesAsked,
    ) -> Result<ProjectRulesRead, Failed>;

    async fn change(
        &self,
        by: ConversationCaller,
        change: RuleChangeRequest,
    ) -> Result<RuleChangeOutcome, Failed>;
}

pub struct ProjectRulesArea {
    pub rules: Arc<dyn RulesOfProjects>,
}

impl ProjectRulesArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<nessa_contract_sessions::methods::ProjectsListRules, _>(&area)
            .on::<nessa_contract_sessions::methods::ProjectsChangeRule, _>(&area)
    }
}
