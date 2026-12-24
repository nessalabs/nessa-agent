use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use nessa_contract_sessions::shapes::{
    ConversationListResult, ConversationObserveCursor, ConversationObserveResult, ConversationView,
};
use nessa_gateway_frame::Caller;
use nessa_product_values::shapes::ConversationErrorCode as Code;
use nessa_product_values::Applied;
use nessa_projection::transcript::{SessionIdentity, TranscriptAttachmentRange, TranscriptPage};
use nessa_session_view::domain::ConversationId;
use nessa_session_view::view::ConversationEarlier;

use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::door::{Opened, Shut};
use crate::reading::{Between, ChatHistory, ChatViews, Pages, Unread};
use crate::refusals::NotRun;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Looked {
    Watch(ConversationId),
    Files(ConversationId),
    Read(ConversationId),
    Earlier(ConversationId, Between),
    List(bool),
    Observe(bool, Option<String>),
    Turn(Opened),
    Pages(Opened, Pages),
    File(Opened, String, u64),
    Who(Opened),
}

#[derive(Default)]
pub struct KeptReads {
    shuts: Option<Shut>,
    view: Option<Value>,
    who: Option<Value>,
    looked: Mutex<Vec<Looked>>,
    faults: Mutex<VecDeque<NotRun>>,
}

fn held<T>(kept: &Mutex<T>) -> MutexGuard<'_, T> {
    kept.lock().unwrap_or_else(PoisonError::into_inner)
}

const NOTHING: NotRun = NotRun {
    code: Code::ConversationNotFound,
    applied: Applied::No,
    beside: None,
};

fn given<T: DeserializeOwned>(kept: &Option<Value>) -> Result<T, NotRun> {
    let kept = kept.clone().ok_or(NOTHING)?;
    Ok(serde_json::from_value(kept).expect("what it was given"))
}

impl KeptReads {
    pub fn showing(view: Value, who: Value) -> Self {
        Self {
            view: Some(view),
            who: Some(who),
            ..Self::default()
        }
    }

    pub fn shut(self, why: Shut) -> Self {
        Self {
            shuts: Some(why),
            ..self
        }
    }

    pub fn looked(&self) -> Vec<Looked> {
        held(&self.looked).clone()
    }

    pub fn next(&self, fault: NotRun) {
        held(&self.faults).push_back(fault);
    }

    fn may(&self, looked: Looked) -> Result<(), Shut> {
        held(&self.looked).push(looked);
        self.shuts.map_or(Ok(()), Err)
    }

    fn look(&self, looked: Looked) -> Result<(), NotRun> {
        held(&self.looked).push(looked);
        held(&self.faults).pop_front().map_or(Ok(()), Err)
    }

    fn see(&self, looked: Looked) -> Result<(), Unread> {
        self.look(looked).map_err(Unread::NotRun)?;
        self.shuts.map_or(Ok(()), |why| Err(Unread::Shut(why)))
    }
}

#[async_trait]
impl ChatViews for KeptReads {
    async fn may_watch(&self, _: &Caller, chat: &ConversationId) -> Result<(), Shut> {
        self.may(Looked::Watch(chat.clone()))
    }

    async fn may_open_files(&self, _: &Caller, chat: &ConversationId) -> Result<(), Shut> {
        self.may(Looked::Files(chat.clone()))
    }

    async fn read(&self, _: &Caller, chat: &ConversationId) -> Result<ConversationView, Unread> {
        self.see(Looked::Read(chat.clone()))?;
        given(&self.view).map_err(Unread::NotRun)
    }

    async fn earlier(
        &self,
        _: &Caller,
        chat: &ConversationId,
        between: Between,
    ) -> Result<ConversationEarlier, Unread> {
        self.see(Looked::Earlier(chat.clone(), between))?;
        Ok(ConversationEarlier {
            conversation_id: chat.to_string(),
            messages: Vec::new(),
            tools: Vec::new(),
            handoffs: Vec::new(),
            more: true,
            truncated: false,
        })
    }

    async fn list(&self, _: &Caller, archived: bool) -> Result<ConversationListResult, Unread> {
        self.see(Looked::List(archived))?;
        Ok(ConversationListResult {
            conversations: Vec::new(),
            complete: true,
            shared_conversation_ids: None,
            server_now_ms: 9,
        })
    }

    async fn observe(
        &self,
        _: &Caller,
        archived: bool,
        from: Option<ConversationObserveCursor>,
    ) -> Result<ConversationObserveResult, Unread> {
        self.see(Looked::Observe(archived, from.map(|from| from.id)))?;
        Ok(ConversationObserveResult {
            conversations: Vec::new(),
            complete: true,
            cursor: None,
        })
    }
}

#[async_trait]
impl ChatHistory for KeptReads {
    async fn turn_now(&self, chat: Opened) -> Result<Option<String>, NotRun> {
        self.look(Looked::Turn(chat))?;
        Ok(Some("turn".to_owned()))
    }

    async fn transcript(&self, chat: Opened, pages: Pages) -> Result<TranscriptPage, NotRun> {
        let id = chat.chat.to_string();
        self.look(Looked::Pages(chat, pages))?;
        Ok(TranscriptPage {
            conversation_id: id.clone(),
            root_conversation_id: id,
            parent_conversation_id: None,
            omitted_turns: 0,
            turns: Vec::new(),
            next: Some(4),
        })
    }

    async fn file(
        &self,
        chat: Opened,
        file: String,
        offset: u64,
    ) -> Result<TranscriptAttachmentRange, NotRun> {
        self.look(Looked::File(chat, file.clone(), offset))?;
        Ok(TranscriptAttachmentRange {
            attachment_id: file,
            mime_type: "text/plain".to_owned(),
            size: offset,
            offset,
            data: String::new(),
            next_offset: None,
        })
    }

    async fn who(&self, chat: Opened) -> Result<SessionIdentity, NotRun> {
        self.look(Looked::Who(chat))?;
        given(&self.who)
    }
}
