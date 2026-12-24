use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use nessa_agent_ports::agent_execution::permissions::PermissionCaller;
use nessa_conversation::application::QuestionChoiceInput;
use nessa_product_values::shapes::ConversationErrorCode as Code;
use nessa_product_values::Applied;
use nessa_session_view::domain::ConversationId;

use crate::answering::{Asked, Questions, Range, Reviews, Shown};
use crate::door::{Commanded, Opened};
use crate::refusals::NotRun;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Came {
    Chosen(String, PermissionCaller),
    Cancelled(String),
    Said(Option<Vec<String>>),
}

#[derive(Clone, Debug)]
struct Waiting {
    owner: String,
    asked: Asked,
    text: Vec<u8>,
    settled: bool,
}

#[derive(Debug, Default)]
pub struct KeptAnswers {
    waiting: Mutex<HashMap<(ConversationId, String), Waiting>>,
    came: Mutex<Vec<(Commanded, Asked, Came)>>,
    faults: Mutex<VecDeque<NotRun>>,
}

fn held<T>(kept: &Mutex<T>) -> MutexGuard<'_, T> {
    kept.lock().unwrap_or_else(PoisonError::into_inner)
}

const fn nothing(code: Code) -> NotRun {
    NotRun {
        code,
        applied: Applied::No,
        beside: None,
    }
}

impl KeptAnswers {
    pub fn ask(&self, owner: &str, chat: ConversationId, asked: Asked, text: &[u8]) {
        let waiting = Waiting {
            owner: owner.to_owned(),
            text: text.to_vec(),
            asked: asked.clone(),
            settled: false,
        };
        held(&self.waiting).insert((chat, asked.key), waiting);
    }

    pub fn next(&self, fault: NotRun) {
        held(&self.faults).push_back(fault);
    }

    pub fn came(&self) -> Vec<(Commanded, Asked, Came)> {
        held(&self.came).clone()
    }

    fn fault(&self) -> Result<(), NotRun> {
        held(&self.faults).pop_front().map_or(Ok(()), Err)
    }

    fn take(&self, by: Commanded, asked: Asked, came: Came) -> Result<(), NotRun> {
        self.fault()?;
        let place = (by.chat.chat.clone(), asked.key.clone());
        let mut waiting = held(&self.waiting);
        let theirs = by.chat.acting.principal_id.as_str();
        let owns = |chat: &ConversationId, kept: &Waiting| *chat == place.0 && kept.owner == theirs;
        if !waiting.iter().any(|((chat, _), kept)| owns(chat, kept)) {
            return Err(nothing(Code::ConversationNotFound));
        }
        let kept = waiting
            .get_mut(&place)
            .filter(|kept| !kept.settled && kept.asked == asked)
            .ok_or(nothing(Code::StalePermission))?;
        kept.settled = true;
        held(&self.came).push((by, asked, came));
        Ok(())
    }

    fn shown(&self, chat: Opened, key: String, range: Range) -> Result<Shown, NotRun> {
        self.fault()?;
        let waiting = held(&self.waiting);
        let kept = waiting
            .get(&(chat.chat, key))
            .filter(|kept| !kept.settled && kept.owner == chat.acting.principal_id.as_str())
            .ok_or(nothing(Code::StalePermission))?;
        let from = usize::try_from(range.offset).unwrap_or(usize::MAX);
        if from >= kept.text.len() {
            return Err(nothing(Code::InvalidRequest));
        }
        let to = kept.text.len().min(from.saturating_add(range.most));
        Ok(Shown {
            bytes: kept.text[from..to].to_vec(),
            total: kept.text.len() as u64,
        })
    }
}

#[async_trait]
impl Reviews for KeptAnswers {
    async fn answer(
        &self,
        by: Commanded,
        review: Asked,
        option: String,
        standing: PermissionCaller,
    ) -> Result<(), NotRun> {
        self.take(by, review, Came::Chosen(option, standing))
    }

    async fn cancel(&self, by: Commanded, review: Asked, reason: String) -> Result<(), NotRun> {
        self.take(by, review, Came::Cancelled(reason))
    }

    async fn show(&self, chat: Opened, key: String, range: Range) -> Result<Shown, NotRun> {
        self.shown(chat, key, range)
    }
}

#[async_trait]
impl Questions for KeptAnswers {
    async fn answer(
        &self,
        by: Commanded,
        question: Asked,
        choices: Option<Vec<QuestionChoiceInput>>,
    ) -> Result<(), NotRun> {
        let said = choices.map(|choices| {
            let of = |choice: QuestionChoiceInput| {
                let picked = choice.own_words.into_iter().chain(choice.values);
                format!("{}={}", choice.key, picked.collect::<Vec<_>>().join("+"))
            };
            choices.into_iter().map(of).collect()
        });
        self.take(by, question, Came::Said(said))
    }

    async fn show(&self, chat: Opened, key: String, range: Range) -> Result<Shown, NotRun> {
        self.shown(chat, key, range)
    }
}
