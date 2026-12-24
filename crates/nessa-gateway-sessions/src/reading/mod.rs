mod bounds;
mod handlers;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_sessions::methods::{
    ConversationList, ConversationObserve, ConversationPeek, ConversationRead,
    ConversationReadAttachment, ConversationReadEarlier, ConversationReadTranscript,
    ConversationSearchTranscript, ConversationWhoami,
};
use nessa_contract_sessions::shapes::{
    ConversationListResult, ConversationObserveCursor, ConversationObserveResult, ConversationView,
};
use nessa_gateway_frame::{Caller, Refused, Routes};
use nessa_product_values::ReadBack;
use nessa_projection::transcript::{SessionIdentity, TranscriptAttachmentRange, TranscriptPage};
use nessa_session_view::domain::ConversationId;
use nessa_session_view::view::{ConversationBound, ConversationEarlier};

use crate::door::{ChatDoor, NotOpened, Opened, Shut};
use crate::refusals::{refused, NotRun};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unread {
    Shut(Shut),
    NotRun(NotRun),
}

impl Unread {
    pub(crate) fn told<E: ReadBack>(self) -> Refused<E> {
        match self {
            Self::Shut(shut) => NotOpened::Shut(shut).told(),
            Self::NotRun(not_run) => refused(not_run),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Between {
    pub before: ConversationBound,
    pub after: Option<ConversationBound>,
}

#[async_trait]
pub trait ChatViews: Send + Sync {
    async fn may_watch(&self, caller: &Caller, chat: &ConversationId) -> Result<(), Shut>;

    async fn may_open_files(&self, caller: &Caller, chat: &ConversationId) -> Result<(), Shut>;

    async fn read(
        &self,
        caller: &Caller,
        chat: &ConversationId,
    ) -> Result<ConversationView, Unread>;

    async fn earlier(
        &self,
        caller: &Caller,
        chat: &ConversationId,
        between: Between,
    ) -> Result<ConversationEarlier, Unread>;

    async fn list(&self, caller: &Caller, archived: bool)
        -> Result<ConversationListResult, Unread>;

    async fn observe(
        &self,
        caller: &Caller,
        archived: bool,
        from: Option<ConversationObserveCursor>,
    ) -> Result<ConversationObserveResult, Unread>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pages {
    pub before: Option<u64>,
    pub most: Option<u64>,
    pub tools: bool,
    pub saying: Option<String>,
}

#[async_trait]
pub trait ChatHistory: Send + Sync {
    async fn turn_now(&self, chat: Opened) -> Result<Option<String>, NotRun>;

    async fn transcript(&self, chat: Opened, pages: Pages) -> Result<TranscriptPage, NotRun>;

    async fn file(
        &self,
        chat: Opened,
        file: String,
        offset: u64,
    ) -> Result<TranscriptAttachmentRange, NotRun>;

    async fn who(&self, chat: Opened) -> Result<SessionIdentity, NotRun>;
}

pub struct ReadingArea {
    pub door: Arc<dyn ChatDoor>,
    pub views: Arc<dyn ChatViews>,
    pub history: Arc<dyn ChatHistory>,
}

impl ReadingArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<ConversationRead, _>(&area)
            .on::<ConversationReadEarlier, _>(&area)
            .on::<ConversationPeek, _>(&area)
            .on::<ConversationList, _>(&area)
            .on::<ConversationObserve, _>(&area)
            .on::<ConversationWhoami, _>(&area)
            .on::<ConversationReadTranscript, _>(&area)
            .on::<ConversationSearchTranscript, _>(&area)
            .on::<ConversationReadAttachment, _>(&area)
    }
}
