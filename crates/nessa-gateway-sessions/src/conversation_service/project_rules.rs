use async_trait::async_trait;
use nessa_contract_sessions::methods::names;
use nessa_conversation::application::{
    ConversationCaller, ConversationService, ProjectRulesRead, RuleChangeOutcome, RuleChangeRequest,
};
use nessa_conversation::refused_command::ChatCommand;

use super::{not_changed, not_read};
use crate::failed::Failed;
use crate::project_rules::{RulesAsked, RulesOfProjects};

pub struct ServiceProjectRules(pub ConversationService);

#[async_trait]
impl RulesOfProjects for ServiceProjectRules {
    async fn read(
        &self,
        by: ConversationCaller,
        asked: RulesAsked,
    ) -> Result<ProjectRulesRead, Failed> {
        self.0
            .project_rules(
                by,
                asked.project,
                asked.rule,
                asked.inactive_too,
                asked.with_history,
            )
            .await
            .map_err(not_read(names::PROJECTS_LIST_RULES))
    }

    async fn change(
        &self,
        by: ConversationCaller,
        change: RuleChangeRequest,
    ) -> Result<RuleChangeOutcome, Failed> {
        self.0
            .change_rule(by, change)
            .await
            .map_err(not_changed(names::PROJECTS_CHANGE_RULE, ChatCommand::Other))
    }
}
