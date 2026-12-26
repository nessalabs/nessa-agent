use super::super::{ConversationCaller, ConversationError, ConversationService, LiveConversation};
use crate::application::{
    AccessAction, ConversationFuture, SettingsAuditRecord, SettingsChange, SettingsOutcome,
};
use crate::domain::{
    startable, Channel, ChannelId, StartableAgent, StepAgents, StepPick, StepPicks,
};
use nessa_agent_domain::agent_execution::executions::{ExecutionId, Initiator};
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use nessa_agent_ports::agent_execution::sessions::{
    HandoffKind, HostMark, NoteCandidates, NoteDelivery, NoteRecord, NoteRequest, NoteState,
    NoteText, SessionSnapshot,
};
use nessa_conversation_core::{
    step_agents::{must_leave, still_says, Step},
    ConversationId,
};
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

const KEY: &str = "who_does_what";
const SURFACE: &str = "nessa";

fn tells_steps(note: &NoteRecord) -> bool {
    note.from_nessa()
        && note.mark.as_ref().is_some_and(|mark| {
            mark.key()
                .strip_prefix(KEY)
                .is_some_and(|rest| rest.starts_with(':'))
        })
}

fn turns_read(snapshot: &SessionSnapshot) -> Vec<&ExecutionId> {
    let opened_after = snapshot
        .handoffs
        .iter()
        .rev()
        .find(|handoff| !matches!(handoff.kind, HandoffKind::Fork { .. }))
        .and_then(|handoff| handoff.after_execution.as_ref());
    let turns = &snapshot.invocations;
    let first = opened_after
        .and_then(|last| {
            turns
                .iter()
                .position(|turn| turn.request.execution_id == *last)
        })
        .map_or(0, |at| at + 1);
    turns[first..]
        .iter()
        .filter(|turn| {
            turn.result.is_none() || turn.provider_report.is_some() || !turn.events.is_empty()
        })
        .map(|turn| &turn.request.execution_id)
        .collect()
}

impl ConversationService {
    pub fn bind_step_agents(&self, store: Arc<dyn StepAgentStore>) {
        let _ = self.inner.creating.step_agents.store.set(store);
    }

    pub fn bind_startable_agents(&self, agents: Arc<dyn StartableAgents>) {
        let _ = self.inner.creating.step_agents.agents.set(agents);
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
        snapshot: &SessionSnapshot,
        candidates: &mut NoteCandidates,
    ) {
        if let Err(error) = self.try_tell_steps(id, live, snapshot, candidates).await {
            tracing::warn!(conversation_id = %id, %error, "the main agent was not told who does what");
        }
    }

    async fn try_tell_steps(
        &self,
        id: &ConversationId,
        live: &LiveConversation,
        snapshot: &SessionSnapshot,
        candidates: &mut NoteCandidates,
    ) -> Result<(), ConversationError> {
        if self.inner.creating.step_agents.bound().is_none() {
            return Ok(());
        }
        let Some(channel) = self.led_by(id).await? else {
            return Ok(());
        };
        if self.profiles_govern(channel.owner()) {
            let waiting = snapshot.notes.iter().zip(snapshot.note_states());
            let waiting = waiting
                .filter(|(note, state)| *state == NoteState::Pending && tells_steps(note))
                .map(|(note, _)| note.id.clone());
            candidates.revoked.extend(waiting);
            return Ok(());
        }
        let Some(current) = self.told_steps(&channel).await else {
            return Ok(());
        };
        let notes: Vec<_> = snapshot
            .notes
            .iter()
            .zip(snapshot.note_states())
            .filter(|(note, _)| tells_steps(note))
            .collect();
        let read = turns_read(snapshot);
        let told =
            match notes.iter().rev().find(
                |(_, state)| matches!(state, NoteState::Assigned(turn) if read.contains(&turn)),
            ) {
                Some((note, _)) => Some(note.text.as_str().to_owned()),
                None if live.agent.settings().instructed() => self.pinned_steps(id).await?,
                None => None,
            };
        let now_ms = self.inner.clock.unix_milliseconds();
        let told = told.as_deref();
        let mut waiting = Vec::new();
        for (note, _) in notes
            .iter()
            .filter(|(note, state)| *state == NoteState::Pending && !note.overdue(now_ms))
        {
            let text = note.text.as_str();
            if still_says(&text, &current.as_str(), told.as_ref()) && !waiting.contains(&text) {
                candidates.authorized.push(note.id.clone());
                waiting.push(text);
            } else {
                candidates.revoked.push(note.id.clone());
            }
        }
        if !must_leave(&current.as_str(), told.as_ref(), &waiting) {
            return Ok(());
        }
        let request = format!("{KEY}:{}", uuid::Uuid::new_v4());
        let mark = HostMark::new(HostMark::NESSA, request.clone())
            .map_err(|_| ConversationError::InvalidInput)?;
        let record = super::super::load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        let owner = record.creation().creator();
        let note = live
            .agent
            .session()
            .record_note(NoteRequest {
                text: NoteText::new(current).map_err(|_| ConversationError::InvalidInput)?,
                delivery: NoteDelivery::NextTurn,
                actor: ActionContext::new(owner.as_str(), SURFACE, request)
                    .map_err(|_| ConversationError::InvalidInput)?,
                author: Initiator::Owner,
                mark: Some(mark),
            })
            .await
            .map_err(super::super::sending::host_notes::note_error)?;
        candidates.authorized.push(note.id);
        Ok(())
    }
}
