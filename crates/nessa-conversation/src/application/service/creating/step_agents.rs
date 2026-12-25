//! Who does each step of a project's work, and telling the project's main
//! agent.
//!
//! ```text
//! creation ──▶ the list goes in the first instructions, and is kept with them
//! a person's message ──▶ current list ≠ last told ──▶ one note with that turn
//! ```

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

/// Where a project's picks are kept.
pub trait StepAgentStore: Send + Sync {
    /// `channel`'s picks. A step nobody picked is left out.
    fn picks(&self, channel: &ChannelId) -> ConversationFuture<'_, StepPicks>;
    /// Keep `pick` for each of `steps`, or take theirs back (`None`), all of
    /// them or none.
    fn set_picks(
        &self,
        channel: &ChannelId,
        steps: &[Step],
        pick: Option<&StepPick>,
    ) -> ConversationFuture<'_, ()>;
}

/// The agents that are installed and signed in on this gateway now.
pub trait StartableAgents: Send + Sync {
    /// Each agent with the models it starts on; `None` while they are still
    /// being looked for.
    fn startable(&self) -> ConversationFuture<'_, Option<Vec<StartableAgent>>>;

    /// The last answer to [`Self::startable`], without waiting for a look in
    /// progress or starting one; `None` before the first. A message being
    /// sent asks this one.
    fn known(&self) -> Option<Vec<StartableAgent>>;
}

impl StepAgentBinding {
    fn bound(&self) -> Option<(&Arc<dyn StepAgentStore>, &Arc<dyn StartableAgents>)> {
        Some((self.store.get()?, self.agents.get()?))
    }
}

/// The picks and the agents, each bound once at startup.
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

/// The turns whose messages the agent's present session was given: those since
/// it was last opened anew, less any that ended before reaching the agent. A
/// session opened anew is carried what was said, but never the notes.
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
    /// Keep who does what in `store`. Until this and
    /// [`Self::bind_startable_agents`] are bound, no agent is told and nothing
    /// can be read or changed.
    pub fn bind_step_agents(&self, store: Arc<dyn StepAgentStore>) {
        let _ = self.inner.creating.step_agents.store.set(store);
    }

    /// Suggest who does what from `agents`.
    pub fn bind_startable_agents(&self, agents: Arc<dyn StartableAgents>) {
        let _ = self.inner.creating.step_agents.agents.set(agents);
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

    /// Who does each step of `channel`'s work.
    ///
    /// # Errors
    /// `ChannelNotFound` for a channel the caller may not change;
    /// `Unavailable` while the agents are still being looked for.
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

    /// Save `pick` for each of `steps`, or take their picks back (`None`),
    /// answering who does what now. Recorded in the settings audit before and
    /// after.
    ///
    /// # Errors
    /// As [`Self::step_agents`]; `InvalidInput` for no steps, or a pick whose
    /// agent, model or level can't start here; `Audit` when the change could
    /// not be recorded.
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
                before: before.clone(),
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

    /// What `channel`'s main agent is told now. Nothing while the agents are
    /// still being looked for, or when the list can't be read: it is told
    /// with a later message.
    pub(in crate::application::service) async fn told_steps(
        &self,
        channel: &Channel,
    ) -> Option<String> {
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

    /// The project whose main agent `id` is.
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

    /// Give the turn about to start who does what, when it changed since the
    /// main agent was last told. Never refuses the message: what can't be
    /// read or kept now is told with a later one.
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
