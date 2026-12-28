use super::sending::telling::{Telling, ToldNotes};
use super::{ConversationError, ConversationService, LiveConversation};
use crate::application::LentToolNames;
use crate::domain::{told_lent_tools, NOTHING_LENT};
use nessa_agent_ports::agent_execution::sessions::NoteCandidates;
use nessa_conversation_core::ConversationId;
use std::sync::Arc;

pub(in crate::application::service) const KEY: &str = "lent_tools";

impl ConversationService {
    pub fn bind_lent_tools(&self, names: Arc<dyn LentToolNames>) {
        assert!(
            self.inner.companions.lent_tools.set(names).is_ok(),
            "lent_tools wired once"
        );
    }

    pub(in crate::application::service) async fn tell_lent_tools(
        &self,
        id: &ConversationId,
        live: &LiveConversation,
        told_notes: &ToldNotes,
        candidates: &mut NoteCandidates,
    ) {
        let told = told_notes.told_before(KEY);
        let telling = match self.lent_now(id, live).await {
            Ok(None) => Telling {
                key: KEY,
                current: told.as_ref().map(|_| NOTHING_LENT.to_owned()),
                told,
            },
            Ok(current) => Telling {
                key: KEY,
                current,
                told,
            },
            Err(error) => {
                tracing::warn!(conversation_id = %id, %error, "the tools lent to a chat could not be read; its agent is not told");
                return;
            }
        };
        if let Err(error) = self
            .tell_latest(id, live, told_notes, telling, candidates)
            .await
        {
            tracing::warn!(conversation_id = %id, %error, "an agent was not told which tools its chat is lent");
        }
    }

    async fn lent_now(
        &self,
        id: &ConversationId,
        live: &LiveConversation,
    ) -> Result<Option<String>, ConversationError> {
        let Some(tools) = self.inner.companions.lent_tools.get() else {
            return Ok(None);
        };
        if !live.agent.about().model_limits().features().tool_use() {
            return Ok(None);
        }
        let standing = self.standing_companions(id).await?;
        if standing.is_empty() || !self.inner.environment.starts_agents_here(id)? {
            return Ok(None);
        }
        let names = tools.names(&standing).await?;
        Ok(told_lent_tools(tools.command(), &names))
    }
}
