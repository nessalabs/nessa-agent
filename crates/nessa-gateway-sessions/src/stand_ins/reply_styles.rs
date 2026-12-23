use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use nessa_conversation::application::ConversationCaller;
use nessa_conversation::domain::{
    ChannelId, ReplyStyle, ReplyStyleSettings, RoleStyles, SettingsScope, StyleRole,
};

use crate::reply_styles::{ReplyStyleChoices, StylesFailed};

type Person = (String, String);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StyleFault {
    Breaks,
    LosesTheAnswer,
}

#[derive(Debug, Default)]
pub struct KeptReplyStyles {
    channels: Mutex<HashSet<(Person, String)>>,
    kept: Mutex<HashMap<(Person, Option<String>), RoleStyles>>,
    faults: Mutex<VecDeque<StyleFault>>,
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

impl KeptReplyStyles {
    pub fn put_channel(&self, owner: &ConversationCaller, channel: &ChannelId) {
        held(&self.channels).insert((person(owner), channel.as_str().to_owned()));
    }

    pub fn next(&self, fault: StyleFault) {
        held(&self.faults).push_back(fault);
    }

    pub fn changed_by(&self) -> Vec<ConversationCaller> {
        held(&self.changed_by).clone()
    }

    fn begin(
        &self,
        by: &ConversationCaller,
        channel: Option<&ChannelId>,
    ) -> Result<Option<StyleFault>, StylesFailed> {
        let fault = held(&self.faults).pop_front();
        if fault == Some(StyleFault::Breaks) {
            return Err(StylesFailed::Unavailable);
        }
        match channel {
            Some(id) if !held(&self.channels).contains(&(person(by), id.as_str().to_owned())) => {
                Err(StylesFailed::ChannelNotFound)
            }
            _ => Ok(fault),
        }
    }

    fn settings(&self, by: &ConversationCaller, channel: Option<ChannelId>) -> ReplyStyleSettings {
        let kept = held(&self.kept);
        let at = |channel: Option<&ChannelId>| {
            kept.get(&(person(by), channel.map(|id| id.as_str().to_owned())))
                .cloned()
                .unwrap_or_default()
        };
        let own = at(channel.as_ref());
        let scope = channel.map_or(SettingsScope::Global, SettingsScope::Channel);
        ReplyStyleSettings::new(scope, at(None), own)
    }
}

#[async_trait]
impl ReplyStyleChoices for KeptReplyStyles {
    async fn read(
        &self,
        by: ConversationCaller,
        channel: Option<ChannelId>,
    ) -> Result<ReplyStyleSettings, StylesFailed> {
        match self.begin(&by, channel.as_ref())? {
            Some(_) => Err(StylesFailed::Unavailable),
            None => Ok(self.settings(&by, channel)),
        }
    }

    async fn choose(
        &self,
        by: ConversationCaller,
        channel: Option<ChannelId>,
        role: StyleRole,
        choice: Option<ReplyStyle>,
    ) -> Result<ReplyStyleSettings, StylesFailed> {
        let fault = self.begin(&by, channel.as_ref())?;
        {
            let mut kept = held(&self.kept);
            let place = kept
                .entry((
                    person(&by),
                    channel.as_ref().map(|id| id.as_str().to_owned()),
                ))
                .or_default();
            if place.get(role) != choice.as_ref() {
                *place = place.with(role, choice);
                held(&self.changed_by).push(by.clone());
            }
        }
        match fault {
            Some(_) => Err(StylesFailed::Unavailable),
            None => Ok(self.settings(&by, channel)),
        }
    }
}
