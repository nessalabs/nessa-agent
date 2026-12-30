use super::super::{
    sending::telling::{Telling, ToldNotes},
    supervised, ConversationCaller, ConversationError, ConversationId, ConversationService,
    LiveConversation,
};
use crate::application::{ChatSetups, SetupAnswerAsk, SetupOutcome};
use crate::domain::{ChatSetup, SetupStands};
use nessa_agent_ports::agent_execution::sessions::NoteCandidates;
use std::time::Duration;

pub(in crate::application::service) const KEY: &str = "worktree_setup";

pub enum SetupChange {
    Answer { commands: Vec<String>, allows: bool },
    TryAgain,
    Close,
}

impl ConversationService {
    pub async fn setup(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<Option<ChatSetup>, ConversationError> {
        self.owner_asks(id, caller).await?;
        Ok(self.setup_now(id)?.filter(|setup| !setup.is_closed))
    }

    fn setup_now(&self, id: &ConversationId) -> Result<Option<ChatSetup>, ConversationError> {
        match self.setups_of(id)? {
            Some(setups) => setups.stands(&self.thread_family(id)),
            None => Ok(None),
        }
    }

    fn setups_of(&self, id: &ConversationId) -> Result<Option<&dyn ChatSetups>, ConversationError> {
        let copies = self.inner.environment.working_copies();
        match copies.and_then(|copies| copies.setups()) {
            Some(setups) if !self.works_elsewhere(id)? => Ok(Some(setups)),
            _ => Ok(None),
        }
    }

    pub async fn change_setup(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        step: SetupChange,
    ) -> Result<SetupOutcome, ConversationError> {
        let service = self.clone();
        supervised(async move {
            let _admission = service.admit().await?;
            service.owner_asks(&id, &caller).await?;
            let Some(setups) = service.setups_of(&id)? else {
                return Ok(SetupOutcome::NothingToAsk);
            };
            let chat = service.thread_family(&id);
            let initiator = caller.principal_id.as_str().to_owned();
            match step {
                SetupChange::Answer { commands, allows } => {
                    let ask = SetupAnswerAsk {
                        chat,
                        commands,
                        allows,
                        initiator,
                    };
                    setups.answer(ask).await
                }
                SetupChange::TryAgain => setups.try_again(chat, initiator).await,
                SetupChange::Close => setups.close(chat, initiator).await,
            }
        })
        .await
    }

    pub async fn wait_for_setup(
        &self,
        id: &ConversationId,
        longest: Duration,
    ) -> Result<Option<ChatSetup>, ConversationError> {
        match self.setups_of(id)? {
            Some(setups) => setups.wait(self.thread_family(id), longest).await,
            None => Ok(None),
        }
    }

    pub(in crate::application::service) async fn tell_setup(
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
        let setup = match self.setup_now(id) {
            Ok(setup) => setup.filter(|setup| setup.stands != SetupStands::Asks),
            Err(error) => {
                tracing::warn!(conversation_id = %id, %error, "how far a chat's setup is could not be read; its agent is not told");
                return;
            }
        };
        let telling = Telling {
            key: KEY,
            current: setup.and_then(|setup| setup.told()).or(told.clone()),
            told,
        };
        if let Err(error) = self
            .tell_latest(id, live, told_notes, telling, candidates)
            .await
        {
            tracing::warn!(conversation_id = %id, %error, "an agent was not told how far its setup is");
        }
    }
}
