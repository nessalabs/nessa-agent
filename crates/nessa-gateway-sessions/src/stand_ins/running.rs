use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use nessa_agent_domain::agent_execution::executions::Initiation;
use nessa_conversation::application::{ConversationCaller, ConversationModelSelection};
use nessa_product_values::shapes::SessionErrorCode as Code;
use nessa_product_values::Applied;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationId, ConversationModelId};
use nessa_session_view::view::{
    ConversationModelChangeEffect, ConversationReorderOutcome, ConversationSandboxView,
};
use nessa_types::agents::AgentId;

use crate::door::Opened;
use crate::refusals::NotRun;
use crate::running::{HowItRuns, Pressed, WaitingTurns};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunningChat {
    owner: (String, String),
    pub agent: AgentId,
    pub model: ConversationModelId,
    pub mode: ConversationApprovalMode,
    pub waiting: Vec<String>,
    pub missed: Vec<String>,
    pub pressed: Vec<(Initiation, bool)>,
    pub context_lost: bool,
    pub sandbox: Option<(u64, ConversationSandboxView)>,
    pub closed: bool,
    pub deleted: bool,
    models: HashMap<String, ConversationModelSelection>,
    modes: HashMap<String, ConversationApprovalMode>,
    switches: HashMap<String, (AgentId, ConversationModelId)>,
    fresh: HashSet<String>,
}

impl RunningChat {
    pub fn of(owner: &ConversationCaller, agent: AgentId, model: ConversationModelId) -> Self {
        Self {
            owner: who(owner),
            agent,
            model,
            mode: ConversationApprovalMode::Ask,
            waiting: Vec::new(),
            missed: Vec::new(),
            pressed: Vec::new(),
            context_lost: false,
            sandbox: None,
            closed: false,
            deleted: false,
            models: HashMap::new(),
            modes: HashMap::new(),
            switches: HashMap::new(),
            fresh: HashSet::new(),
        }
    }
}

#[derive(Debug, Default)]
pub struct KeptRunning {
    chats: Mutex<HashMap<ConversationId, RunningChat>>,
    faults: Mutex<VecDeque<NotRun>>,
    calls: Mutex<Vec<Opened>>,
}

fn who(caller: &ConversationCaller) -> (String, String) {
    (
        caller.organization_id.as_str().to_owned(),
        caller.principal_id.as_str().to_owned(),
    )
}

fn held<T>(kept: &Mutex<T>) -> MutexGuard<'_, T> {
    kept.lock().unwrap_or_else(PoisonError::into_inner)
}

fn nothing(code: Code) -> NotRun {
    NotRun {
        code,
        applied: Applied::No,
        beside: None,
    }
}

const ANOTHER_REQUEST: NotRun = NotRun {
    code: Code::RequestReused,
    applied: Applied::Unknown,
    beside: None,
};

fn a_turn(id: &str) -> Result<(), NotRun> {
    if id.trim().is_empty() {
        Err(nothing(Code::InvalidRequest))
    } else {
        Ok(())
    }
}

impl KeptRunning {
    pub fn put(&self, id: ConversationId, chat: RunningChat) {
        held(&self.chats).insert(id, chat);
    }

    pub fn chat(&self, id: &ConversationId) -> Option<RunningChat> {
        held(&self.chats).get(id).cloned()
    }

    pub fn next(&self, fault: NotRun) {
        held(&self.faults).push_back(fault);
    }

    pub fn calls(&self) -> Vec<Opened> {
        held(&self.calls).clone()
    }

    fn on<T>(
        &self,
        opened: Opened,
        run: impl FnOnce(&mut RunningChat, String) -> Result<T, NotRun>,
    ) -> Result<T, NotRun> {
        held(&self.calls).push(opened.clone());
        if let Some(fault) = held(&self.faults).pop_front() {
            return Err(fault);
        }
        if opened.acting.actor().is_err() {
            return Err(nothing(Code::InvalidRequest));
        }
        let mut chats = held(&self.chats);
        let chat = chats
            .get_mut(&opened.chat)
            .filter(|chat| chat.owner == who(&opened.acting))
            .ok_or(nothing(Code::SessionNotFound))?;
        if chat.deleted {
            return Err(nothing(Code::SessionDeleted));
        }
        run(chat, opened.acting.action_id)
    }
}

#[async_trait]
impl HowItRuns for KeptRunning {
    async fn set_model(
        &self,
        chat: Opened,
        only_on: Option<AgentId>,
        model: ConversationModelId,
    ) -> Result<ConversationModelSelection, NotRun> {
        self.on(chat, |chat, request| {
            if let Some(selected) = chat.models.get(&request) {
                return if selected.model == model {
                    Ok(selected.clone())
                } else {
                    Err(ANOTHER_REQUEST)
                };
            }
            if only_on.is_some_and(|agent| agent != chat.agent) {
                return Err(nothing(Code::SelectionChanged));
            }
            if chat.model == model {
                return Err(nothing(Code::ModelChangeNotApplied));
            }
            chat.model = model.clone();
            let selected = ConversationModelSelection {
                model,
                approval_mode: chat.mode,
                effect: ConversationModelChangeEffect::NextTurn,
            };
            chat.models.insert(request, selected.clone());
            Ok(selected)
        })
    }

    async fn switch_agent(
        &self,
        chat: Opened,
        agent: AgentId,
        model: ConversationModelId,
    ) -> Result<Option<ConversationApprovalMode>, NotRun> {
        self.on(chat, |chat, request| {
            let asked = (agent, model);
            if let Some(made) = chat.switches.get(&request) {
                return if *made == asked {
                    Ok(Some(chat.mode))
                } else {
                    Err(ANOTHER_REQUEST)
                };
            }
            if chat.agent == agent {
                return Err(nothing(Code::InvalidRequest));
            }
            (chat.agent, chat.model) = asked.clone();
            chat.switches.insert(request, asked);
            Ok(Some(chat.mode))
        })
    }

    async fn set_approval_mode(
        &self,
        chat: Opened,
        mode: ConversationApprovalMode,
    ) -> Result<ConversationApprovalMode, NotRun> {
        self.on(chat, |chat, request| {
            if chat.modes.get(&request).is_some_and(|kept| *kept != mode) {
                return Err(ANOTHER_REQUEST);
            }
            if chat.modes.insert(request, mode).is_none() {
                chat.mode = mode;
            }
            Ok(mode)
        })
    }

    async fn start_fresh(&self, chat: Opened) -> Result<bool, NotRun> {
        self.on(chat, |chat, request| {
            if chat.fresh.contains(&request) {
                return Ok(true);
            }
            if std::mem::take(&mut chat.context_lost) {
                chat.fresh.insert(request);
                Ok(true)
            } else {
                Err(nothing(Code::InvalidRequest))
            }
        })
    }

    async fn reset_sandbox(
        &self,
        chat: Opened,
        expected_lease: Option<u64>,
    ) -> Result<ConversationSandboxView, NotRun> {
        self.on(chat, |chat, _| {
            let (lease, sandbox) = chat
                .sandbox
                .as_mut()
                .ok_or(nothing(Code::EnvironmentNotConfigured))?;
            if expected_lease.is_some_and(|expected| expected != *lease) {
                return Err(nothing(Code::SessionSetupChanged));
            }
            *lease += 1;
            sandbox.generation += 1;
            Ok(sandbox.clone())
        })
    }
}

#[async_trait]
impl WaitingTurns for KeptRunning {
    async fn reorder(
        &self,
        chat: Opened,
        turns: Vec<String>,
    ) -> Result<ConversationReorderOutcome, NotRun> {
        self.on(chat, |chat, _| {
            turns.iter().try_for_each(|turn| a_turn(turn))?;
            let asked: HashSet<_> = turns.iter().collect();
            if turns.len() != chat.waiting.len() || asked != chat.waiting.iter().collect() {
                return Ok(ConversationReorderOutcome::QueueChanged);
            }
            if turns == chat.waiting {
                return Ok(ConversationReorderOutcome::Unchanged);
            }
            chat.waiting = turns;
            Ok(ConversationReorderOutcome::Applied)
        })
    }

    async fn ask_again(&self, by: Pressed, turn: String) -> Result<(), NotRun> {
        self.on(by.chat, |chat, _| {
            if chat.missed.contains(&turn) {
                chat.pressed.push((by.started, by.offers_remember));
                Ok(())
            } else {
                Err(nothing(Code::InvalidRequest))
            }
        })
    }

    async fn remove(&self, chat: Opened, turn: String) -> Result<bool, NotRun> {
        self.on(chat, |chat, _| {
            a_turn(&turn)?;
            let before = chat.waiting.len();
            chat.waiting.retain(|waiting| *waiting != turn);
            Ok(chat.waiting.len() != before)
        })
    }

    async fn close(&self, chat: Opened) -> Result<(), NotRun> {
        self.on(chat, |chat, _| {
            chat.closed = true;
            Ok(())
        })
    }
}
