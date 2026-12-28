use std::collections::{HashSet, VecDeque};
use std::sync::{Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_conversation::application::{
    ConversationCaller, ConversationError, DecisionForCall, VoiceRead, VoiceReadAnswer,
};
use nessa_gateway_frame::Caller;
use nessa_session_view::domain::ConversationId;

use crate::door::Shut;
use crate::voice::application::AutoPickPause;
use crate::voice::{CallDoor, DecisionsUnread, WaitingDecisions};

fn held<T>(kept: &Mutex<T>) -> MutexGuard<'_, T> {
    kept.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug, Default)]
pub struct StandInCallDoor {
    shuts: Option<Shut>,
    closed: HashSet<ConversationId>,
    read: Mutex<Vec<(String, ConversationId)>>,
    called: Mutex<Vec<(String, ConversationId)>>,
}

impl StandInCallDoor {
    pub fn shut(why: Shut) -> Self {
        Self {
            shuts: Some(why),
            ..Self::default()
        }
    }

    pub fn closed_to(chat: ConversationId) -> Self {
        Self {
            closed: HashSet::from([chat]),
            ..Self::default()
        }
    }

    pub fn read(&self) -> Vec<(String, ConversationId)> {
        held(&self.read).clone()
    }

    pub fn called(&self) -> Vec<(String, ConversationId)> {
        held(&self.called).clone()
    }

    fn answer(&self, chat: &ConversationId) -> Result<(), Shut> {
        match self.shuts {
            Some(why) => Err(why),
            None if self.closed.contains(chat) => Err(Shut::NotAllowed),
            None => Ok(()),
        }
    }
}

#[async_trait]
impl CallDoor for StandInCallDoor {
    async fn may_read(&self, caller: &Caller, chat: &ConversationId) -> Result<(), Shut> {
        let person = caller.principal().as_str().to_owned();
        held(&self.read).push((person, chat.clone()));
        self.answer(chat)
    }

    async fn may_call_about(&self, caller: &Caller, chat: &ConversationId) -> Result<(), Shut> {
        let person = caller.principal().as_str().to_owned();
        held(&self.called).push((person, chat.clone()));
        self.answer(chat)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Paused {
    Began(String),
    Ended(String, u64),
}

#[derive(Debug, Default)]
pub struct KeptDecisions {
    waiting: Mutex<Vec<(ConversationCaller, DecisionForCall)>>,
    answers: Mutex<VecDeque<Result<VoiceReadAnswer, DecisionsUnread>>>,
    read: Mutex<Vec<VoiceRead>>,
    paused: Mutex<Vec<Paused>>,
    stamps_lost: Mutex<usize>,
}

impl KeptDecisions {
    pub fn put(&self, owner: &ConversationCaller, decision: DecisionForCall) {
        held(&self.waiting).push((owner.clone(), decision));
    }

    pub fn answers(&self, answer: Result<VoiceReadAnswer, DecisionsUnread>) {
        held(&self.answers).push_back(answer);
    }

    pub fn loses_the_next_stamp(&self) {
        *held(&self.stamps_lost) += 1;
    }

    pub fn read(&self) -> Vec<VoiceRead> {
        held(&self.read).clone()
    }

    pub fn paused(&self) -> Vec<Paused> {
        held(&self.paused).clone()
    }

    pub fn pause_ended_at(&self, chat: &ConversationId) -> Option<u64> {
        held(&self.waiting)
            .iter()
            .find(|(_, decision)| &decision.conversation_id == chat)
            .and_then(|(_, decision)| decision.ask.call_pause_ended_at_ms)
    }

    fn of(&self, by: &ConversationCaller) -> Vec<DecisionForCall> {
        held(&self.waiting)
            .iter()
            .filter(|(owner, _)| {
                owner.organization_id == by.organization_id && owner.principal_id == by.principal_id
            })
            .map(|(_, decision)| decision.clone())
            .collect()
    }

    fn shown_to(&self, by: &ConversationCaller) -> Vec<DecisionForCall> {
        let mut waiting = self.of(by);
        waiting.retain(|decision| {
            let asked_of = decision.ask.asked_of.as_deref();
            decision.ask.shown_at_ms.is_some()
                && decision.ask.access.is_none()
                && asked_of.is_none_or(|person| person == by.principal_id.as_str())
        });
        waiting
    }
}

#[async_trait]
impl WaitingDecisions for KeptDecisions {
    async fn waiting(
        &self,
        by: &ConversationCaller,
    ) -> Result<Vec<DecisionForCall>, DecisionsUnread> {
        Ok(self.shown_to(by))
    }

    async fn chat_of(
        &self,
        by: &ConversationCaller,
        ask: &str,
    ) -> Result<ConversationId, DecisionsUnread> {
        self.shown_to(by)
            .into_iter()
            .find(|decision| decision.ask.ask_id == ask)
            .map(|decision| decision.conversation_id)
            .ok_or(DecisionsUnread::NotWaiting)
    }

    async fn read(
        &self,
        by: &ConversationCaller,
        chat: &ConversationId,
        ask: &str,
        what: VoiceRead,
    ) -> Result<VoiceReadAnswer, DecisionsUnread> {
        let theirs = self.of(by);
        if !theirs
            .iter()
            .any(|decision| &decision.conversation_id == chat)
        {
            return Err(DecisionsUnread::NotFound);
        }
        if self.chat_of(by, ask).await.as_ref() != Ok(chat) {
            return Err(DecisionsUnread::NotWaiting);
        }
        held(&self.read).push(what);
        held(&self.answers).pop_front().unwrap_or_else(|| {
            Ok(VoiceReadAnswer {
                text: "What was said.".to_owned(),
                next: None,
                refused: None,
            })
        })
    }
}

#[async_trait]
impl AutoPickPause for KeptDecisions {
    async fn began(&self, _: &OrganizationId, person: &PrincipalId) {
        held(&self.paused).push(Paused::Began(person.as_str().to_owned()));
    }

    async fn ended(
        &self,
        organization: &OrganizationId,
        person: &PrincipalId,
        at_ms: u64,
    ) -> Result<(), ConversationError> {
        let mut lost = held(&self.stamps_lost);
        if *lost > 0 {
            *lost -= 1;
            return Err(ConversationError::Metadata);
        }
        held(&self.paused).push(Paused::Ended(person.as_str().to_owned(), at_ms));
        for (owner, decision) in held(&self.waiting).iter_mut() {
            let asked_of = decision.ask.asked_of.as_deref();
            let theirs = asked_of.unwrap_or(owner.principal_id.as_str()) == person.as_str();
            if &owner.organization_id == organization && theirs {
                let kept = decision.ask.call_pause_ended_at_ms.unwrap_or(0);
                decision.ask.call_pause_ended_at_ms = Some(kept.max(at_ms));
            }
        }
        Ok(())
    }
}
