use super::super::{
    sending::telling::{Telling, ToldNotes},
    ConversationError, ConversationId, ConversationService, LiveConversation,
};
use crate::domain::ChatDatabases;
use nessa_agent_ports::agent_execution::sessions::NoteCandidates;

pub(in crate::application::service) const KEY: &str = "worktree_databases";

impl ConversationService {
    fn databases_of(
        &self,
        id: &ConversationId,
    ) -> Result<Option<ChatDatabases>, ConversationError> {
        match self.copies_here(id)? {
            Some(copies) => copies.databases(&self.copy_holder(id)?),
            None => Ok(None),
        }
    }

    pub(in crate::application::service) async fn tell_databases(
        &self,
        id: &ConversationId,
        live: &LiveConversation,
        told_notes: &ToldNotes,
        candidates: &mut NoteCandidates,
    ) {
        if !live.agent.about().model_limits().features().tool_use() {
            return;
        }
        let told = told_notes.told_before(KEY);
        let databases = match self.databases_of(id) {
            Ok(databases) => databases,
            Err(error) => {
                tracing::warn!(conversation_id = %id, %error, "a chat's own databases could not be read; its agent is not told");
                return;
            }
        };
        let telling = Telling {
            key: KEY,
            current: match databases {
                Some(databases) => databases.told_after(told.as_deref()),
                None => told.clone(),
            },
            told,
        };
        if let Err(error) = self
            .tell_latest(id, live, told_notes, telling, candidates)
            .await
        {
            tracing::warn!(conversation_id = %id, %error, "an agent was not told which databases are its own");
        }
    }
}
