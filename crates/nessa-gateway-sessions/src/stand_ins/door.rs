use std::sync::{Mutex, PoisonError};

use async_trait::async_trait;
use nessa_auth_ports::domain::PrincipalId;
use nessa_conversation::application::AccessAction;
use nessa_gateway_frame::Caller;
use nessa_session_view::domain::ConversationId;

use crate::door::{themselves, ChatDoor, Opened, Shut};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    pub method: &'static str,
    pub principal: String,
    pub chat: ConversationId,
    pub request_id: String,
    pub when_deleted: AccessAction,
}

#[derive(Debug, Default)]
pub struct StandInDoor {
    shuts: Option<Shut>,
    opens_as: Option<PrincipalId>,
    hides: Option<(Option<ConversationId>, Shut)>,
    asked: Mutex<Vec<Asked>>,
    read: Mutex<Vec<ConversationId>>,
}

impl StandInDoor {
    pub fn shut(why: Shut) -> Self {
        Self {
            shuts: Some(why),
            ..Self::default()
        }
    }

    pub fn opening_as(person: PrincipalId) -> Self {
        Self {
            opens_as: Some(person),
            ..Self::default()
        }
    }

    pub fn hiding(why: Shut) -> Self {
        Self {
            hides: Some((None, why)),
            ..Self::default()
        }
    }

    pub fn hiding_only(chat: ConversationId, why: Shut) -> Self {
        Self {
            hides: Some((Some(chat), why)),
            ..Self::default()
        }
    }

    pub fn read(&self) -> Vec<ConversationId> {
        self.read
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn asked(&self) -> Vec<Asked> {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

#[async_trait]
impl ChatDoor for StandInDoor {
    async fn open(
        &self,
        method: &'static str,
        caller: &Caller,
        chat: ConversationId,
        request_id: String,
        when_deleted: AccessAction,
    ) -> Result<Opened, Shut> {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Asked {
                method,
                principal: caller.principal().as_str().to_owned(),
                chat: chat.clone(),
                request_id: request_id.clone(),
                when_deleted,
            });
        if let Some(why) = self.shuts {
            return Err(why);
        }
        let mut acting = themselves(caller, request_id);
        if let Some(person) = &self.opens_as {
            acting.principal_id = person.clone();
        }
        Ok(Opened { chat, acting })
    }

    async fn may_read(&self, _: &Caller, chat: &ConversationId) -> Result<(), Shut> {
        self.read
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(chat.clone());
        match &self.hides {
            Some((hidden, why)) if hidden.as_ref().is_none_or(|hidden| hidden == chat) => Err(*why),
            _ => Ok(()),
        }
    }
}
