use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use nessa_agent_ports::agent_execution::commands::{CreationStage, MutationOutcome, MutationStage};
use nessa_agent_ports::agent_execution::executions::AdmissionNotice;
use nessa_agent_ports::agent_execution::sessions::{NoteDelivery, NoteState};
use nessa_conversation::application::{
    ConversationCaller, RequestedAgent, RequestedConversation, SubmissionMode, SubmittedMessage,
};
use nessa_conversation::domain::{ChannelId, ProfileId};
use nessa_product_values::shapes::ConversationErrorCode as Code;
use nessa_product_values::Applied;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationId};
use nessa_session_view::view::{ConversationDisposition, SubmissionReceipt};

use crate::door::{Commanded, Opened};
use crate::refusals::NotRun;
use crate::sending::{Fork, LeftNote, NewChats, Notes, Progress, ReplyTimes, SentTurn, Turns};

type Request = (String, String);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptTurn {
    pub id: String,
    pub message: SubmittedMessage,
    pub steers: bool,
    pub offers_remember: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptNote {
    pub text: String,
    pub delivery: NoteDelivery,
    pub left: LeftNote,
}

#[derive(Clone, Debug)]
pub struct SentChat {
    owner: (String, String),
    made: Request,
    asked: String,
    pub mode: ConversationApprovalMode,
    pub from: Option<Fork>,
    pub profile: Option<ProfileId>,
    pub turns: HashMap<Request, KeptTurn>,
    pub stops: HashMap<Request, String>,
    pub notes: HashMap<Request, KeptNote>,
}

#[derive(Debug, Default)]
pub struct KeptSending {
    chats: Mutex<HashMap<ConversationId, SentChat>>,
    made: Mutex<HashSet<Request>>,
    faults: Mutex<VecDeque<NotRun>>,
    commands: Mutex<Vec<Commanded>>,
}

const STARTS_IN: ConversationApprovalMode = ConversationApprovalMode::Auto;

fn held<T>(kept: &Mutex<T>) -> MutexGuard<'_, T> {
    kept.lock().unwrap_or_else(PoisonError::into_inner)
}

fn who(caller: &ConversationCaller) -> (String, String) {
    (
        caller.organization_id.as_str().to_owned(),
        caller.principal_id.as_str().to_owned(),
    )
}

fn request(caller: &ConversationCaller) -> Request {
    let principal = caller.principal_id.as_str().to_owned();
    (principal, caller.action_id.clone())
}

fn nothing(code: Code) -> NotRun {
    NotRun {
        code,
        applied: Applied::No,
        beside: None,
    }
}

const CONFLICT: NotRun = NotRun {
    code: Code::SubmissionConflict,
    applied: Applied::Unknown,
    beside: None,
};

const fn steers(mode: SubmissionMode) -> bool {
    matches!(mode, SubmissionMode::Steer)
}

fn asked(wanted: &RequestedConversation) -> String {
    let agent = wanted.agent.as_ref().map(|agent| match agent {
        RequestedAgent::Known(agent) => agent.name(),
        RequestedAgent::Unknown => "unknown",
    });
    format!(
        "{:?} {:?} {:?} {:?} {:?}",
        agent, wanted.model, wanted.approval_mode, wanted.environment, wanted.channel
    )
}

const SETTLED: Progress = Progress {
    stage: MutationStage::Settled,
    outcome: Some(MutationOutcome::Dispatched),
};

const ALREADY_FINAL: Progress = Progress {
    stage: MutationStage::Settled,
    outcome: Some(MutationOutcome::AlreadyFinal),
};

impl KeptSending {
    pub fn next(&self, fault: NotRun) {
        held(&self.faults).push_back(fault);
    }

    pub fn chat(&self, id: &ConversationId) -> Option<SentChat> {
        held(&self.chats).get(id).cloned()
    }

    pub fn commands(&self) -> Vec<Commanded> {
        held(&self.commands).clone()
    }

    fn fault(&self) -> Result<(), NotRun> {
        held(&self.faults).pop_front().map_or(Ok(()), Err)
    }

    fn put(&self, chat: Opened, made: SentChat) -> Result<(), NotRun> {
        let mut chats = held(&self.chats);
        if let Some(kept) = chats.get(&chat.chat) {
            return if kept.owner != made.owner {
                Err(nothing(Code::ConversationNotFound))
            } else if kept.made == made.made && kept.asked != made.asked {
                Err(CONFLICT)
            } else {
                Ok(())
            };
        }
        held(&self.made).insert(made.made.clone());
        chats.insert(chat.chat, made);
        Ok(())
    }

    fn on<T>(
        &self,
        chat: &Opened,
        run: impl FnOnce(&mut SentChat) -> Result<T, NotRun>,
    ) -> Result<T, NotRun> {
        self.fault()?;
        let mut chats = held(&self.chats);
        let kept = chats
            .get_mut(&chat.chat)
            .filter(|kept| kept.owner == who(&chat.acting))
            .ok_or(nothing(Code::ConversationNotFound))?;
        run(kept)
    }

    fn command<T>(
        &self,
        by: &Commanded,
        run: impl FnOnce(&mut SentChat, Request) -> Result<T, NotRun>,
    ) -> Result<T, NotRun> {
        held(&self.commands).push(by.clone());
        self.on(&by.chat, |chat| run(chat, request(&by.by)))
    }
}

fn made(chat: &Opened, asked: String, mode: ConversationApprovalMode) -> SentChat {
    SentChat {
        owner: who(&chat.acting),
        made: request(&chat.acting),
        asked,
        mode,
        from: None,
        profile: None,
        turns: HashMap::new(),
        stops: HashMap::new(),
        notes: HashMap::new(),
    }
}

#[async_trait]
impl NewChats for KeptSending {
    async fn starts_in(
        &self,
        _: &ConversationCaller,
        _: Option<&ChannelId>,
    ) -> Result<ConversationApprovalMode, NotRun> {
        Ok(STARTS_IN)
    }

    async fn create(&self, chat: Opened, wanted: RequestedConversation) -> Result<(), NotRun> {
        self.fault()?;
        let mode = wanted.approval_mode.unwrap_or(STARTS_IN);
        let made = made(&chat, asked(&wanted), mode);
        self.put(chat, made)
    }

    async fn created(
        &self,
        chat: Opened,
        wanted: RequestedConversation,
    ) -> Result<Option<CreationStage>, NotRun> {
        self.fault()?;
        let by = request(&chat.acting);
        if !held(&self.made).contains(&by) {
            return Ok(None);
        }
        let same = held(&self.chats)
            .get(&chat.chat)
            .is_some_and(|kept| kept.made == by && kept.asked == asked(&wanted));
        if same {
            Ok(Some(CreationStage::Ready))
        } else {
            Err(nothing(Code::SubmissionConflict))
        }
    }

    async fn fork(&self, chat: Opened, of: Fork) -> Result<(), NotRun> {
        self.fault()?;
        let source = Opened {
            chat: of.source.clone(),
            acting: chat.acting.clone(),
        };
        let mode = self.on(&source, |kept| Ok(kept.mode))?;
        let mut made = made(&chat, format!("{of:?}"), mode);
        made.from = Some(of);
        self.put(chat, made)
    }

    async fn set_profile(
        &self,
        chat: Opened,
        profile: ProfileId,
        if_unbound: bool,
    ) -> Result<bool, NotRun> {
        self.on(&chat, |kept| {
            if if_unbound && kept.profile.is_some() {
                return Ok(false);
            }
            kept.profile = Some(profile);
            Ok(true)
        })
    }
}

#[async_trait]
impl Turns for KeptSending {
    async fn submit(&self, by: Commanded, turn: SentTurn) -> Result<SubmissionReceipt, NotRun> {
        let SentTurn {
            id,
            message,
            mode,
            offers_remember,
            queued,
        } = turn;
        self.command(&by, |chat, request| {
            let receipt = SubmissionReceipt {
                execution_id: id.clone(),
                disposition: ConversationDisposition::Settled,
            };
            if let Some(kept) = chat.turns.get(&request) {
                let same = kept.id == id && kept.message == message && kept.steers == steers(mode);
                return if same { Ok(receipt) } else { Err(CONFLICT) };
            }
            let turn = KeptTurn {
                id,
                message,
                steers: steers(mode),
                offers_remember,
            };
            chat.turns.insert(request, turn);
            if let Some(queued) = queued {
                queued.admitted();
            }
            Ok(SubmissionReceipt {
                disposition: ConversationDisposition::Queued,
                ..receipt
            })
        })
    }

    async fn submitted(
        &self,
        by: Commanded,
        turn: String,
        message: SubmittedMessage,
        mode: SubmissionMode,
    ) -> Result<Option<Progress>, NotRun> {
        self.command(&by, |chat, request| match chat.turns.get(&request) {
            None => Ok(None),
            Some(kept)
                if kept.id == turn && kept.message == message && kept.steers == steers(mode) =>
            {
                Ok(Some(SETTLED))
            }
            Some(_) => Err(nothing(Code::SubmissionConflict)),
        })
    }

    async fn stop(&self, by: Commanded, turn: String) -> Result<Progress, NotRun> {
        self.command(&by, |chat, request| {
            let stopped = chat.stops.entry(request).or_insert_with(|| turn.clone());
            if *stopped == turn {
                Ok(ALREADY_FINAL)
            } else {
                Err(CONFLICT)
            }
        })
    }

    async fn stopped(&self, by: Commanded, turn: String) -> Result<Option<Progress>, NotRun> {
        self.command(&by, |chat, request| match chat.stops.get(&request) {
            None => Ok(None),
            Some(stopped) if *stopped == turn => Ok(Some(ALREADY_FINAL)),
            Some(_) => Err(nothing(Code::SubmissionConflict)),
        })
    }
}

#[async_trait]
impl Notes for KeptSending {
    async fn leave(
        &self,
        by: Commanded,
        text: String,
        delivery: NoteDelivery,
    ) -> Result<LeftNote, NotRun> {
        self.command(&by, |chat, request| {
            if let Some(kept) = chat.notes.get(&request) {
                return if kept.text == text && kept.delivery == delivery {
                    Ok(kept.left.clone())
                } else {
                    Err(nothing(Code::IdempotencyConflict))
                };
            }
            let left = LeftNote {
                id: format!("note-{}", chat.notes.len() + 1),
                accepted_at_ms: 7,
                state: match delivery {
                    NoteDelivery::NextTurn => NoteState::Pending,
                    NoteDelivery::RecordOnly => NoteState::Recorded,
                },
            };
            let note = KeptNote {
                text,
                delivery,
                left: left.clone(),
            };
            chat.notes.insert(request, note);
            Ok(left)
        })
    }

    async fn left(&self, by: Commanded) -> Result<Option<LeftNote>, NotRun> {
        self.command(&by, |chat, request| {
            Ok(chat.notes.get(&request).map(|kept| kept.left.clone()))
        })
    }
}

#[derive(Clone, Debug, Default)]
pub struct StandInTimes(Arc<Mutex<Vec<(ConversationId, String)>>>);

struct Queued(StandInTimes, ConversationId, String);

impl AdmissionNotice for Queued {
    fn admitted(&self) {
        held(&self.0 .0).push((self.1.clone(), self.2.clone()));
    }
}

impl StandInTimes {
    pub fn queued(&self) -> Vec<(ConversationId, String)> {
        held(&self.0).clone()
    }
}

impl ReplyTimes for StandInTimes {
    fn asked_now(&self, chat: &ConversationId, turn: &str) -> Arc<dyn AdmissionNotice> {
        Arc::new(Queued(self.clone(), chat.clone(), turn.to_owned()))
    }
}
