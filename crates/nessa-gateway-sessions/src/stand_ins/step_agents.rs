use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use nessa_conversation::application::ConversationCaller;
use nessa_conversation::domain::{
    startable, ChannelDefaults, ChannelId, StartableAgent, StepAgents, StepPick, StepPicks,
};
use nessa_conversation_core::step_agents::Step;

use crate::step_agents::{StepAgentChoices, StepsFailed};

type Owned = (String, String, String);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepFault {
    Breaks,
    LosesTheAnswer,
}

pub struct KeptStepAgents {
    project: ChannelDefaults,
    agents: Vec<StartableAgent>,
    channels: Mutex<HashSet<Owned>>,
    kept: Mutex<HashMap<String, StepPicks>>,
    faults: Mutex<VecDeque<StepFault>>,
    changed_by: Mutex<Vec<ConversationCaller>>,
}

fn held<T>(kept: &Mutex<T>) -> MutexGuard<'_, T> {
    kept.lock().unwrap_or_else(PoisonError::into_inner)
}

fn owned(by: &ConversationCaller, channel: &ChannelId) -> Owned {
    (
        by.organization_id.as_str().to_owned(),
        by.principal_id.as_str().to_owned(),
        channel.as_str().to_owned(),
    )
}

impl KeptStepAgents {
    pub fn new(project: ChannelDefaults, agents: Vec<StartableAgent>) -> Self {
        Self {
            project,
            agents,
            channels: Mutex::default(),
            kept: Mutex::default(),
            faults: Mutex::default(),
            changed_by: Mutex::default(),
        }
    }

    pub fn put_channel(&self, owner: &ConversationCaller, channel: &ChannelId) {
        held(&self.channels).insert(owned(owner, channel));
    }

    pub fn next(&self, fault: StepFault) {
        held(&self.faults).push_back(fault);
    }

    pub fn changed_by(&self) -> Vec<ConversationCaller> {
        held(&self.changed_by).clone()
    }

    fn begin(
        &self,
        by: &ConversationCaller,
        channel: &ChannelId,
    ) -> Result<Option<StepFault>, StepsFailed> {
        let fault = held(&self.faults).pop_front();
        if fault == Some(StepFault::Breaks) {
            return Err(StepsFailed::Unavailable);
        }
        if held(&self.channels).contains(&owned(by, channel)) {
            Ok(fault)
        } else {
            Err(StepsFailed::ChannelNotFound)
        }
    }

    fn picks(&self, channel: &ChannelId) -> StepPicks {
        held(&self.kept)
            .get(channel.as_str())
            .cloned()
            .unwrap_or_default()
    }

    fn answer(&self, channel: &ChannelId) -> StepAgents {
        StepAgents::of(&self.project, &self.picks(channel), &self.agents)
    }
}

#[async_trait]
impl StepAgentChoices for KeptStepAgents {
    async fn read(
        &self,
        by: ConversationCaller,
        channel: ChannelId,
    ) -> Result<StepAgents, StepsFailed> {
        match self.begin(&by, &channel)? {
            Some(_) => Err(StepsFailed::Unavailable),
            None => Ok(self.answer(&channel)),
        }
    }

    async fn choose(
        &self,
        by: ConversationCaller,
        channel: ChannelId,
        steps: Vec<Step>,
        pick: Option<StepPick>,
    ) -> Result<StepAgents, StepsFailed> {
        let fault = self.begin(&by, &channel)?;
        let offered = pick
            .as_ref()
            .is_none_or(|pick| startable(pick, &self.agents).is_some());
        if steps.is_empty() || !offered {
            return Err(StepsFailed::NotOffered);
        }
        let before = self.picks(&channel);
        let after = before.with(&steps, pick.as_ref());
        if after != before {
            held(&self.kept).insert(channel.as_str().to_owned(), after);
            held(&self.changed_by).push(by);
        }
        match fault {
            Some(_) => Err(StepsFailed::Unavailable),
            None => Ok(self.answer(&channel)),
        }
    }
}
