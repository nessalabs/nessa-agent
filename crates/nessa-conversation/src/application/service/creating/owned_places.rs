use super::super::super::AgentToolSource;
use super::super::{
    conversation_session, load_conversation, ConversationCaller, ConversationError, ConversationId,
    ConversationService,
};
use super::{other_machines::PlaceOfChat, owned_threads::Preparation};
use crate::application::Base;
use crate::domain::{BranchWords, Channel};
use nessa_agent_domain::agent_execution::{executions::ExecutionId, subagents::AgentLifetimeId};
use nessa_agent_ports::agent_execution::commands::CreationFailure;
use nessa_types::agents::AgentId;

impl ConversationService {
    pub(super) async fn starter_admits(
        &self,
        source: &AgentToolSource,
        caller: &ConversationCaller,
    ) -> Result<(AgentLifetimeId, bool), CreationFailure<ConversationError>> {
        let refused = CreationFailure::Target;
        let unavailable = || refused(ConversationError::Unavailable);
        let ownership = self.inner.ownership.as_ref().ok_or_else(unavailable)?;
        let (chat, execution) = (source.conversation(), source.execution());
        let starter = self.resolve(chat, caller).await.map_err(refused)?;
        if starter.agent.state().running().map(ExecutionId::as_str) != Some(execution) {
            return Err(unavailable());
        }
        let stopped = self.captured_stop_actor(chat, execution, caller).await;
        if stopped.map_err(refused)?.is_some() {
            return Err(unavailable());
        }
        let session = conversation_session(chat);
        let lifetime = ownership.coordinator.active_lifetime_for_session(&session);
        let lifetime = lifetime.ok_or_else(unavailable)?;
        let (principal, surface) = (caller.principal_id.as_str(), &caller.surface_id);
        let replay = self.creation_spawned(principal, surface, &caller.action_id);
        if let (Some(limit), false) = (ownership.live_threads, replay) {
            if self.threads_at_work(ownership, &lifetime, limit).await >= limit {
                return Err(refused(ConversationError::ThreadLimit));
            }
        }
        Ok((lifetime, replay))
    }

    fn place_of_thread(
        &self,
        starter: &ConversationId,
        channel: Option<&Channel>,
        place: Option<&str>,
    ) -> Result<Option<Base>, ConversationError> {
        let is_wanted = channel.is_some_and(Channel::own_branches);
        let is_here = place.is_none_or(|place| place == "here");
        let is_by_itself = is_wanted && is_here && !self.works_elsewhere(starter)?;
        Ok(is_by_itself.then_some(Base::ByItself))
    }

    pub(super) async fn place_owned_thread(
        &self,
        parent: &ConversationId,
        id: &ConversationId,
        caller: &ConversationCaller,
        preparation: &Preparation,
        about: Option<BranchWords>,
    ) -> Result<(), ConversationError> {
        let (principal, surface) = (caller.principal_id.as_str(), &caller.surface_id);
        if self.creation_spawned(principal, surface, &caller.action_id) {
            return Ok(());
        }
        let (channel, _) = self.thread_start(parent).await?;
        let channel = self.channel_for_creation(caller, channel.as_ref()).await?;
        let place = preparation.environment.as_deref();
        let Some(place) = place.filter(|place| *place != "here") else {
            let _creation = self.inner.records.creation().lock(id).await;
            let is_there = load_conversation(self.inner.metadata.as_ref(), id).await?;
            let base = self.place_of_thread(parent, channel.as_ref(), None)?;
            if is_there.is_some() || base.is_none() {
                return Ok(());
            }
            let ask = PlaceOfChat {
                base,
                channel: channel.as_ref(),
                started_by: Some(parent),
                about,
            };
            return self.start_from(id, ask, caller).await;
        };
        let agent = preparation.agent.as_deref();
        let agent = agent.map(|name| AgentId::parse(name).ok_or(ConversationError::InvalidInput));
        let agent = self.agent_to_start(agent.transpose()?, channel.as_ref())?;
        let folder = match self.own_folder(parent)? {
            None => self.start_folder(channel.as_ref()),
            own => own,
        };
        self.place_on_a_machine(id, place, folder, agent, caller)
            .await
            .map(drop)
    }

    pub(super) async fn withdraw_place(
        &self,
        parent: &ConversationId,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) {
        let machines = self.inner.environment.other_machines();
        if machines.is_none() && matches!(self.has_own_copy(id), Ok(false)) {
            return;
        }
        let Ok(_admission) = self.agent_thread_admission(&[parent]).await else {
            return;
        };
        let (principal, surface) = (caller.principal_id.as_str(), &caller.surface_id);
        if self.creation_spawned(principal, surface, &caller.action_id) {
            return;
        }
        if let Some(machines) = machines {
            machines.withdraw(id).await;
        }
        if let Err(error) = self.takes_its_copy_back(id, caller).await {
            tracing::warn!(%error, thread = %id, "the worktree of a refused thread goes later");
        }
    }

    async fn takes_its_copy_back(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<(), ConversationError> {
        if !self.has_own_copy(id)? {
            return Ok(());
        }
        let ask = PlaceOfChat {
            base: None,
            channel: None,
            started_by: None,
            about: None,
        };
        self.start_from(id, ask, caller).await
    }
}
