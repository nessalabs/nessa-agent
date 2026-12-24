use nessa_contract_sessions::shapes::{
    ConversationListResult, ConversationObserveCursor, ConversationObserveResult, ConversationView,
};
use nessa_gateway_frame::Caller;
use nessa_product_values::shapes::ConversationErrorCode;
use nessa_session_view::domain::ConversationId;
use nessa_session_view::view::{ConversationBound, ConversationEarlier};

use super::chat_access::ChatAccess;
use super::conversation::{self, fitted_list, observe_list, read_list, read_view};
use super::read_access::{admit_command_target, admit_list, peer_artifact_read};
use super::shared_chat;
use crate::conversation::application::{
    AccessAction, ConversationError, ConversationService, ReadOpening,
};

#[derive(Debug)]
pub enum NotRead {
    Refused(&'static str),
    Failed(ConversationError),
}

impl From<&'static str> for NotRead {
    fn from(code: &'static str) -> Self {
        Self::Refused(code)
    }
}

impl From<ConversationError> for NotRead {
    fn from(error: ConversationError) -> Self {
        Self::Failed(error)
    }
}

impl ChatAccess {
    fn chats(&self) -> Result<&ConversationService, &'static str> {
        let service = self.state().conversation.service.as_deref();
        service.ok_or(ConversationErrorCode::ConversationsNotConfigured.as_str())
    }

    pub async fn may_watch(
        &self,
        caller: &Caller,
        chat: &ConversationId,
    ) -> Result<(), &'static str> {
        self.chats()?;
        let (state, session) = (self.state(), caller.session());
        admit_command_target(state, session, chat, AccessAction::Act).await?;
        self.reads(caller, chat).await
    }

    pub async fn may_open_files(
        &self,
        caller: &Caller,
        chat: &ConversationId,
    ) -> Result<(), &'static str> {
        self.chats()?;
        peer_artifact_read(self.state(), caller.session(), chat)
            .await
            .map(|_| ())
    }

    pub async fn read(
        &self,
        caller: &Caller,
        chat: &ConversationId,
    ) -> Result<ConversationView, NotRead> {
        self.may_watch(caller, chat).await?;
        let read = read_view(
            self.state(),
            self.chats()?,
            caller.session(),
            chat,
            caller.frame(),
            ReadOpening::Open,
            None,
        )
        .await?;
        Ok(read.view)
    }

    pub async fn earlier(
        &self,
        caller: &Caller,
        chat: &ConversationId,
        before: &ConversationBound,
        after: Option<&ConversationBound>,
    ) -> Result<ConversationEarlier, NotRead> {
        self.may_watch(caller, chat).await?;
        let (state, session) = (self.state(), caller.session());
        if let Some(page) = shared_chat::read_earlier(state, session, chat, before, after).await? {
            return Ok(page);
        }
        let by = conversation::caller(session, caller.frame().to_owned());
        Ok(self.chats()?.read_earlier(chat, &by, before, after).await?)
    }

    pub async fn list(
        &self,
        caller: &Caller,
        archived: bool,
    ) -> Result<ConversationListResult, NotRead> {
        let (state, session) = (self.state(), caller.session());
        let scope = admit_list(state, session).await?;
        let (service, frame) = (self.chats()?, caller.frame());
        let (listed, _) = read_list(state, service, session, archived, frame, &scope).await?;
        Ok(fitted_list(listed, frame))
    }

    pub async fn observe(
        &self,
        caller: &Caller,
        archived: bool,
        from: Option<ConversationObserveCursor>,
    ) -> Result<ConversationObserveResult, NotRead> {
        let (state, session) = (self.state(), caller.session());
        let scope = admit_list(state, session).await?;
        let (service, frame) = (self.chats()?, caller.frame());
        Ok(observe_list(state, service, session, archived, from, frame, &scope).await?)
    }
}
