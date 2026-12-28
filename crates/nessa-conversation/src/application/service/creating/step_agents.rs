use super::super::sending::telling::{Telling, ToldNotes};
use super::super::{ConversationCaller, ConversationError, ConversationService, LiveConversation};
use crate::application::{
    AccessAction, ConversationFuture, SettingsAuditRecord, SettingsChange, SettingsOutcome,
};
use crate::domain::{
    startable, Channel, ChannelId, StartableAgent, StepAgents, StepPick, StepPicks,
};
use nessa_agent_ports::agent_execution::sessions::NoteCandidates;
use nessa_conversation_core::{step_agents::Step, ConversationId};
use std::sync::{Arc, OnceLock};

pub trait StepAgentStore: Send + Sync {
    fn picks(&self, channel: &ChannelId) -> ConversationFuture<'_, StepPicks>;
    fn set_picks(
        &self,
        channel: &ChannelId,
        steps: &[Step],
        pick: Option<&StepPick>,
    ) -> ConversationFuture<'_, ()>;
}

pub trait StartableAgents: Send + Sync {
    fn startable(&self) -> ConversationFuture<'_, Option<Vec<StartableAgent>>>;

    fn known(&self) -> Option<Vec<StartableAgent>>;
}

type Bound<'a> = (&'a Arc<dyn StepAgentStore>, &'a Arc<dyn StartableAgents>);

impl StepAgentBinding {
    fn bound(&self) -> Option<Bound<'_>> {
        Some((self.store.get()?, self.agents.get()?))
    }
}

#[derive(Default)]
pub struct StepAgentBinding {
    store: OnceLock<Arc<dyn StepAgentStore>>,
    agents: OnceLock<Arc<dyn StartableAgents>>,
    changes: tokio::sync::Mutex<()>,
}

pub(in crate::application::service) const KEY: &str = "who_does_what";

impl ConversationService {
    pub fn bind_step_agents(&self, store: Arc<dyn StepAgentStore>) {
        assert!(
            self.inner.creating.step_agents.store.set(store).is_ok(),
            "step_agents.store wired once"
        );
    }

    pub fn bind_startable_agents(&self, agents: Arc<dyn StartableAgents>) {
        assert!(
            self.inner.creating.step_agents.agents.set(agents).is_ok(),
            "agents wired once"
        );
    }

    pub async fn startable_agents(&self) -> Result<Option<Vec<StartableAgent>>, ConversationError> {
        match self.inner.creating.step_agents.agents.get() {
            Some(agents) => agents.startable().await,
            None => Ok(None),
        }
    }

    async fn steps_of(
        &self,
        channel: &Channel,
        agents: &[StartableAgent],
    ) -> Result<StepAgents, ConversationError> {
        let (store, _) = self
            .inner
            .creating
            .step_agents
            .bound()
            .ok_or(ConversationError::Unavailable)?;
        let picks = store.picks(channel.id()).await?;
        Ok(StepAgents::of(channel.defaults(), &picks, agents))
    }

    async fn settings_channel(
        &self,
        caller: &ConversationCaller,
        id: &ChannelId,
    ) -> Result<Channel, ConversationError> {
        if id.is_default() {
            return Err(ConversationError::ChannelNotFound);
        }
        self.channel_for_action(caller, id, AccessAction::ChannelSettings)
            .await
    }

    pub async fn step_agents(
        &self,
        caller: &ConversationCaller,
        channel: &ChannelId,
    ) -> Result<StepAgents, ConversationError> {
        let channel = self.settings_channel(caller, channel).await?;
        let (_, agents) = self
            .inner
            .creating
            .step_agents
            .bound()
            .ok_or(ConversationError::Unavailable)?;
        let agents = agents
            .startable()
            .await?
            .ok_or(ConversationError::Unavailable)?;
        let _saved = self.inner.creating.step_agents.changes.lock().await;
        self.steps_of(&channel, &agents).await
    }

    pub async fn set_step_agents(
        &self,
        caller: &ConversationCaller,
        channel: &ChannelId,
        steps: Vec<Step>,
        pick: Option<StepPick>,
    ) -> Result<StepAgents, ConversationError> {
        let _admission = self.admit().await?;
        if steps.is_empty() {
            return Err(ConversationError::InvalidInput);
        }
        let _change = self.inner.creating.step_agents.changes.lock().await;
        let channel = self.settings_channel(caller, channel).await?;
        let (store, agents) = self
            .inner
            .creating
            .step_agents
            .bound()
            .ok_or(ConversationError::Unavailable)?;
        let agents = agents
            .startable()
            .await?
            .ok_or(ConversationError::Unavailable)?;
        if pick
            .as_ref()
            .is_some_and(|pick| startable(pick, &agents).is_none())
        {
            return Err(ConversationError::InvalidInput);
        }
        let before = store.picks(channel.id()).await?;
        let after = before.with(&steps, pick.as_ref());
        let answer = StepAgents::of(channel.defaults(), &after, &agents);
        if after == before {
            return Ok(answer);
        }
        let operation = uuid::Uuid::new_v4().to_string();
        let record = |outcome| SettingsAuditRecord {
            operation_id: operation.clone(),
            caller: caller.clone(),
            change: SettingsChange::StepAgents {
                channel: channel.id().clone(),
                steps: steps.clone(),
                before: Box::new(before.clone()),
                requested: pick.clone(),
            },
            outcome,
        };
        self.record_setting(record(SettingsOutcome::Requested))
            .await?;
        if let Err(error) = store.set_picks(channel.id(), &steps, pick.as_ref()).await {
            if self
                .record_setting(record(SettingsOutcome::Failed))
                .await
                .is_err()
            {
                tracing::warn!("a failed change of who does what was not recorded");
            }
            return Err(error);
        }
        self.record_setting(record(SettingsOutcome::Applied {
            changed: true,
            coordinator: Some(channel.coordinator_id()),
        }))
        .await?;
        Ok(answer)
    }

    pub(in crate::application) async fn told_steps(&self, channel: &Channel) -> Option<String> {
        if self.profiles_govern(channel.owner()) {
            return None;
        }
        let (_, agents) = self.inner.creating.step_agents.bound()?;
        let agents = agents.known()?;
        match self.steps_of(channel, &agents).await {
            Ok(steps) => steps.told(channel.defaults(), &agents),
            Err(error) => {
                tracing::warn!(channel_id = %channel.id(), %error, "who does what could not be read");
                None
            }
        }
    }

    async fn led_by(&self, id: &ConversationId) -> Result<Option<Channel>, ConversationError> {
        let Some(store) = self.channel_store() else {
            return Ok(None);
        };
        let Some(channel) = store.channel_of(id).await? else {
            return Ok(None);
        };
        Ok(store
            .get(&channel)
            .await?
            .filter(|channel| *id == channel.coordinator_id()))
    }

    pub(in crate::application::service) async fn tell_steps(
        &self,
        id: &ConversationId,
        live: &LiveConversation,
        told_notes: &ToldNotes,
        candidates: &mut NoteCandidates,
    ) {
        if let Err(error) = self.try_tell_steps(id, live, told_notes, candidates).await {
            tracing::warn!(conversation_id = %id, %error, "the main agent was not told who does what");
        }
    }

    async fn try_tell_steps(
        &self,
        id: &ConversationId,
        live: &LiveConversation,
        told_notes: &ToldNotes,
        candidates: &mut NoteCandidates,
    ) -> Result<(), ConversationError> {
        if self.inner.creating.step_agents.bound().is_none() {
            return Ok(());
        }
        let Some(channel) = self.led_by(id).await? else {
            return Ok(());
        };
        if self.profiles_govern(channel.owner()) {
            let telling = Telling {
                key: KEY,
                current: None,
                told: None,
            };
            return self
                .tell_latest(id, live, told_notes, telling, candidates)
                .await;
        }
        let Some(current) = self.told_steps(&channel).await else {
            return Ok(());
        };
        let told = match told_notes.told_before(KEY) {
            Some(told) => Some(told),
            None if live.agent.settings().instructed() => self.pinned_steps(id).await?,
            None => None,
        };
        let telling = Telling {
            key: KEY,
            current: Some(current),
            told,
        };
        self.tell_latest(id, live, told_notes, telling, candidates)
            .await
    }
}
