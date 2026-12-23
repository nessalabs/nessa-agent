use std::sync::{Mutex, PoisonError};

use async_trait::async_trait;
use nessa_auth::domain::PrincipalId;
use nessa_conversation::application::{AccessAction, ConversationCaller};
use nessa_gateway_frame::Caller;
use nessa_protocol::conversation::domain::ConversationId;

use crate::door::{ChatDoor, Opened, Shut};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    pub principal: String,
    pub chat: ConversationId,
    pub request_id: String,
    pub when_deleted: AccessAction,
}

#[derive(Debug, Default)]
pub struct StandInDoor {
    shuts: Option<Shut>,
    opens_as: Option<PrincipalId>,
    asked: Mutex<Vec<Asked>>,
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
        caller: &Caller,
        chat: ConversationId,
        request_id: String,
        when_deleted: AccessAction,
    ) -> Result<Opened, Shut> {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Asked {
                principal: caller.principal().as_str().to_owned(),
                chat: chat.clone(),
                request_id: request_id.clone(),
                when_deleted,
            });
        if let Some(why) = self.shuts {
            return Err(why);
        }
        Ok(Opened {
            chat,
            acting: ConversationCaller {
                organization_id: caller.organization().clone(),
                principal_id: self.opens_as.as_ref().unwrap_or(caller.principal()).clone(),
                surface_id: caller.credential().as_str().to_owned(),
                action_id: request_id,
                person: None,
            },
        })
    }
}
