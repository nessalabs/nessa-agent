use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use nessa_agent_domain::agent_execution::prompts::ViewId;
use nessa_conversation::application::ConversationCaller;
use nessa_conversation::domain::{
    ChannelId, ProjectTool, SettingsScope, StoredTools, SuggestionStands, ToolSettings,
    ToolSuggestion, ToolWay, ToolWays,
};

use crate::project_tools::{ToolChoices, ToolsFailed};

type Person = (String, String);
type Place = (Person, String);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolFault {
    Breaks,
    LosesTheAnswer,
}

#[derive(Debug, Default)]
pub struct KeptTools {
    channels: Mutex<HashSet<Place>>,
    usual: Mutex<HashMap<Person, ToolWays>>,
    own: Mutex<HashMap<Place, ToolWays>>,
    quiet: Mutex<HashSet<Person>>,
    asked: Mutex<HashMap<Place, ToolSuggestion>>,
    faults: Mutex<VecDeque<ToolFault>>,
    changed_by: Mutex<Vec<ConversationCaller>>,
}

fn held<T>(kept: &Mutex<T>) -> MutexGuard<'_, T> {
    kept.lock().unwrap_or_else(PoisonError::into_inner)
}

fn person(by: &ConversationCaller) -> Person {
    (
        by.organization_id.as_str().to_owned(),
        by.principal_id.as_str().to_owned(),
    )
}

fn place(by: &ConversationCaller, channel: &ChannelId) -> Place {
    (person(by), channel.as_str().to_owned())
}

impl KeptTools {
    pub fn put_channel(&self, owner: &ConversationCaller, channel: &ChannelId) {
        held(&self.channels).insert(place(owner, channel));
    }

    pub fn ask(&self, owner: &ConversationCaller, channel: &ChannelId, asked: ToolSuggestion) {
        held(&self.asked).insert(place(owner, channel), asked);
    }

    pub fn next(&self, fault: ToolFault) {
        held(&self.faults).push_back(fault);
    }

    pub fn changed_by(&self) -> Vec<ConversationCaller> {
        held(&self.changed_by).clone()
    }

    fn begin(
        &self,
        by: &ConversationCaller,
        channel: Option<&ChannelId>,
    ) -> Result<Option<ToolFault>, ToolsFailed> {
        let fault = held(&self.faults).pop_front();
        if fault == Some(ToolFault::Breaks) {
            return Err(ToolsFailed::Unavailable);
        }
        match channel {
            Some(id) if !held(&self.channels).contains(&place(by, id)) => {
                Err(ToolsFailed::ChannelNotFound)
            }
            _ => Ok(fault),
        }
    }

    fn end(
        &self,
        fault: Option<ToolFault>,
        by: &ConversationCaller,
        channel: Option<ChannelId>,
    ) -> Result<ToolSettings, ToolsFailed> {
        if fault.is_some() {
            return Err(ToolsFailed::Unavailable);
        }
        let at = channel.as_ref().map(|id| place(by, id));
        let stored = StoredTools {
            usual: held(&self.usual)
                .get(&person(by))
                .copied()
                .unwrap_or_default(),
            channel: at
                .as_ref()
                .and_then(|at| held(&self.own).get(at).copied())
                .unwrap_or_default(),
            suggests: !held(&self.quiet).contains(&person(by)),
            suggestion: at
                .as_ref()
                .and_then(|at| held(&self.asked).get(at).cloned()),
        };
        Ok(ToolSettings {
            scope: channel.map_or(SettingsScope::Global, SettingsScope::Channel),
            stored,
        })
    }
}

#[async_trait]
impl ToolChoices for KeptTools {
    async fn read(
        &self,
        by: ConversationCaller,
        channel: Option<ChannelId>,
    ) -> Result<ToolSettings, ToolsFailed> {
        let fault = self.begin(&by, channel.as_ref())?;
        self.end(fault, &by, channel)
    }

    async fn choose(
        &self,
        by: ConversationCaller,
        channel: Option<ChannelId>,
        tool: ProjectTool,
        way: Option<ToolWay>,
    ) -> Result<ToolSettings, ToolsFailed> {
        let fault = self.begin(&by, channel.as_ref())?;
        let change = |ways: &mut ToolWays| {
            if ways.get(tool) != way {
                *ways = ways.with(tool, way);
                held(&self.changed_by).push(by.clone());
            }
        };
        match &channel {
            Some(id) => change(held(&self.own).entry(place(&by, id)).or_default()),
            None => change(held(&self.usual).entry(person(&by)).or_default()),
        }
        self.end(fault, &by, channel)
    }

    async fn let_suggest(
        &self,
        by: ConversationCaller,
        on: bool,
    ) -> Result<ToolSettings, ToolsFailed> {
        let fault = self.begin(&by, None)?;
        let mut quiet = held(&self.quiet);
        let changed = match on {
            true => quiet.remove(&person(&by)),
            false => quiet.insert(person(&by)),
        };
        drop(quiet);
        if changed {
            held(&self.changed_by).push(by.clone());
        }
        self.end(fault, &by, None)
    }

    async fn answer(
        &self,
        by: ConversationCaller,
        channel: ChannelId,
        view: ViewId,
        added: Vec<ProjectTool>,
    ) -> Result<ToolSettings, ToolsFailed> {
        let fault = self.begin(&by, Some(&channel))?;
        let at = place(&by, &channel);
        {
            let mut asked = held(&self.asked);
            let asked = asked
                .get_mut(&at)
                .filter(|asked| asked.view == view && asked.stands.waits())
                .ok_or(ToolsFailed::NotAsked)?;
            if added.iter().any(|tool| !asked.tools.contains(tool)) {
                return Err(ToolsFailed::NotNamed);
            }
            if added.is_empty() {
                asked.stands = SuggestionStands::NotNow;
            } else {
                asked.stands = SuggestionStands::Added;
                asked.tools.clone_from(&added);
            }
        }
        let mut own = held(&self.own);
        let ways = own.entry(at).or_default();
        for tool in added {
            *ways = ways.with(tool, Some(ToolWay::Always));
        }
        drop(own);
        held(&self.changed_by).push(by.clone());
        self.end(fault, &by, Some(channel))
    }
}
