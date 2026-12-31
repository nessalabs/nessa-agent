use super::super::{
    sending::telling::{Telling, ToldNotes},
    supervised, ConversationCaller, ConversationError, ConversationId, ConversationService,
    LiveConversation,
};
use crate::application::{AskToSetBack, DatabaseOutcome};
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

    pub async fn own_databases(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<Option<ChatDatabases>, ConversationError> {
        self.owner_asks(id, caller).await?;
        self.databases_of(id)
    }

    pub async fn set_database_back(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        (path, may_replace): (String, bool),
        request: String,
    ) -> Result<DatabaseOutcome, ConversationError> {
        let service = self.clone();
        supervised(async move {
            service
                .sets_database_back(&id, &caller, (path, may_replace), request)
                .await
        })
        .await
    }

    async fn sets_database_back(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        (path, may_replace): (String, bool),
        request: String,
    ) -> Result<DatabaseOutcome, ConversationError> {
        let _threads = self.thread_admission(id).await;
        let _admission = self.admit().await?;
        self.owner_asks(id, caller).await?;
        let holder = self.copy_holder(id)?;
        let mut chats = self.all_in(&holder)?;
        chats.push(id.clone());
        chats.sort_by_key(ToString::to_string);
        chats.dedup();
        let Some(copies) = self.copies_here(id)? else {
            return Ok(DatabaseOutcome::NoCopy);
        };
        let ask = AskToSetBack {
            chat: holder.clone(),
            path,
            may_replace,
            request,
            initiator: caller.principal_id.as_str().to_owned(),
        };
        let _held = self.nothing_starts_in(&chats).await?;
        self.owner_asks(id, caller).await?;
        if let Some(answered) = copies.set_back_before(&ask)? {
            return Ok(answered);
        }
        self.still_stands(&holder).await?;
        self.none_works(&chats).await?;
        copies.set_database_back(ask).await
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
