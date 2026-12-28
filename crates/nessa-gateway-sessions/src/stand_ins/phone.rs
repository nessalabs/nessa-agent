use std::sync::{Mutex, PoisonError};

use async_trait::async_trait;
use nessa_gateway_frame::Caller;
use nessa_session_view::domain::ConversationApprovalMode;

use crate::door::Shut;
use crate::standings::PhoneDoor;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhoneAsked {
    Start(Option<ConversationApprovalMode>, ConversationApprovalMode),
    Files(usize),
    Remember,
}

#[derive(Debug, Default)]
pub struct StandInPhone {
    forbids: Option<Shut>,
    asked: Mutex<Vec<PhoneAsked>>,
}

impl StandInPhone {
    pub fn forbidding(why: Shut) -> Self {
        Self {
            forbids: Some(why),
            ..Self::default()
        }
    }

    pub fn asked(&self) -> Vec<PhoneAsked> {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn may(&self, asked: PhoneAsked) -> Result<(), Shut> {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(asked);
        self.forbids.map_or(Ok(()), Err)
    }
}

#[async_trait]
impl PhoneDoor for StandInPhone {
    async fn may_start_in(
        &self,
        _: &Caller,
        asked: Option<ConversationApprovalMode>,
        otherwise: ConversationApprovalMode,
    ) -> Result<(), Shut> {
        self.may(PhoneAsked::Start(asked, otherwise))
    }

    async fn may_link_files(&self, _: &Caller, files: usize) -> Result<(), Shut> {
        self.may(PhoneAsked::Files(files))
    }

    async fn may_remember(&self, _: &Caller) -> Result<(), Shut> {
        self.may(PhoneAsked::Remember)
    }
}
