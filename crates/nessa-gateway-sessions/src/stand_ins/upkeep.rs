use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use nessa_artifacts::application::ChatArtifacts;
use nessa_conversation::application::ConversationCaller;
use nessa_product_values::Applied;
use nessa_protocol::product_contract::generated::ConversationErrorCode;
use nessa_session_view::domain::{ConversationId, ConversationTitle};

use crate::door::Opened;
use crate::failed::Failed;
use crate::upkeep::ChatUpkeep;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chat {
    pub organization: String,
    pub owner: String,
    pub said: bool,
    pub title: Option<ConversationTitle>,
    pub archived: bool,
    pub deleted: Option<(ConversationCaller, ChatArtifacts)>,
}

impl Chat {
    pub fn of(owner: &ConversationCaller, said: bool) -> Self {
        Self {
            organization: owner.organization_id.as_str().to_owned(),
            owner: owner.principal_id.as_str().to_owned(),
            said,
            title: None,
            archived: false,
            deleted: None,
        }
    }

    fn belongs_to(&self, caller: &ConversationCaller) -> bool {
        self.organization == caller.organization_id.as_str()
            && self.owner == caller.principal_id.as_str()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Breaks,
    LosesTheAnswer,
}

#[derive(Debug, Default)]
pub struct KeptUpkeep {
    chats: Mutex<HashMap<ConversationId, Chat>>,
    faults: Mutex<VecDeque<Fault>>,
    calls: Mutex<usize>,
}

const LOST: Failed = Failed {
    code: ConversationErrorCode::ConversationStorageUnavailable,
    applied: Applied::Unknown,
};

fn nothing(code: ConversationErrorCode) -> Failed {
    Failed {
        code,
        applied: Applied::No,
    }
}

fn held<T>(kept: &Mutex<T>) -> MutexGuard<'_, T> {
    kept.lock().unwrap_or_else(PoisonError::into_inner)
}

fn same_request(one: &ConversationCaller, other: &ConversationCaller) -> bool {
    one.organization_id == other.organization_id
        && one.principal_id == other.principal_id
        && one.surface_id == other.surface_id
        && one.action_id == other.action_id
}

fn known(caller: &ConversationCaller) -> Result<(), Failed> {
    caller
        .actor()
        .map(|_| ())
        .map_err(|_| nothing(ConversationErrorCode::InvalidRequest))
}

impl KeptUpkeep {
    pub fn put(&self, id: ConversationId, chat: Chat) {
        held(&self.chats).insert(id, chat);
    }

    pub fn chat(&self, id: &ConversationId) -> Option<Chat> {
        held(&self.chats).get(id).cloned()
    }

    pub fn next(&self, fault: Fault) {
        held(&self.faults).push_back(fault);
    }

    pub fn calls(&self) -> usize {
        *held(&self.calls)
    }

    fn change(
        &self,
        opened: &Opened,
        change: impl FnOnce(&mut Chat) -> Result<bool, Failed>,
    ) -> Result<bool, Failed> {
        *held(&self.calls) += 1;
        let fault = held(&self.faults).pop_front();
        if fault == Some(Fault::Breaks) {
            return Err(LOST);
        }
        known(&opened.acting)?;
        let mut chats = held(&self.chats);
        let chat = chats
            .get_mut(&opened.chat)
            .filter(|chat| chat.belongs_to(&opened.acting))
            .ok_or(nothing(ConversationErrorCode::ConversationNotFound))?;
        let changed = change(chat)?;
        if fault == Some(Fault::LosesTheAnswer) {
            return Err(LOST);
        }
        Ok(changed)
    }

    fn list_change(
        &self,
        opened: &Opened,
        change: impl FnOnce(&mut Chat) -> bool,
    ) -> Result<bool, Failed> {
        self.change(opened, |chat| {
            if chat.deleted.is_some() {
                return Err(nothing(ConversationErrorCode::ConversationDeleted));
            }
            Ok(chat.said && change(chat))
        })
    }
}

#[async_trait]
impl ChatUpkeep for KeptUpkeep {
    async fn rename(&self, chat: Opened, title: ConversationTitle) -> Result<bool, Failed> {
        self.list_change(&chat, |chat| {
            chat.title.replace(title.clone()).as_ref() != Some(&title)
        })
    }

    async fn archive(&self, chat: Opened, archived: bool) -> Result<bool, Failed> {
        self.list_change(&chat, |chat| {
            std::mem::replace(&mut chat.archived, archived) != archived
        })
    }

    async fn delete(&self, opened: Opened, artifacts: ChatArtifacts) -> Result<bool, Failed> {
        self.change(&opened, |chat| match &chat.deleted {
            None => {
                chat.deleted = Some((opened.acting.clone(), artifacts));
                Ok(true)
            }
            Some((by, _)) if !same_request(by, &opened.acting) => Ok(false),
            Some((_, chose)) if *chose != artifacts => {
                Err(nothing(ConversationErrorCode::IdempotencyConflict))
            }
            Some(_) => Ok(true),
        })
    }
}
