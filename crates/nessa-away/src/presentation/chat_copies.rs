use super::{asker, chat_of, logged};
use crate::{
    application::{AddCopy, ChatCopies},
    domain::AwayError,
};
use async_trait::async_trait;
use nessa_contract_machines::{
    methods::{
        ChatCopiesAdd, ChatCopiesAddError, ChatCopiesClose, ChatCopiesCloseError, ChatCopiesDelete,
        ChatCopiesDeleteError, ChatCopiesGet, ChatCopiesGetError, ChatCopiesOpen,
        ChatCopiesOpenError, ChatCopiesPack, ChatCopiesPackError,
    },
    shapes::{
        ChatCopiesAddParams, ChatCopiesCloseParams, ChatCopiesDeleteParams, ChatCopiesGetParams,
        ChatCopiesOpenParams, ChatCopiesPackParams, ChatCopiesPackResult, ChatCopy,
        ChatCopyErrorCode,
    },
};
use nessa_gateway_frame::{reason, Caller, Handle, Refused, Routes};
use nessa_product_values::{shapes::EmptyResult, SharedRefusal};
use std::sync::Arc;

pub struct ChatCopiesArea {
    pub copies: Arc<ChatCopies>,
}

fn code(error: &AwayError) -> ChatCopyErrorCode {
    match error {
        AwayError::AtWork | AwayError::Stays(_) => ChatCopyErrorCode::CopyAtWork,
        AwayError::History(_) => ChatCopyErrorCode::CopyUnfit,
        AwayError::Refused(_) | AwayError::NoSession => ChatCopyErrorCode::CopyNotNow,
        AwayError::Unrecorded(_) => ChatCopyErrorCode::AuditUnavailable,
        _ => ChatCopyErrorCode::Unavailable,
    }
}

macro_rules! from_away {
    ($($error:ident { $($code:ident)* } never { $($never:ident)* })*) => {$(
        impl From<AwayError> for Refused<$error> {
            fn from(error: AwayError) -> Self {
                let because = match code(&error) {
                    $(ChatCopyErrorCode::$code => reason!($error, $code),)*
                    $(ChatCopyErrorCode::$never => {
                        return Self::UnknownShared(SharedRefusal::Unavailable)
                    })*
                };
                match code(&error) {
                    ChatCopyErrorCode::Unavailable | ChatCopyErrorCode::AuditUnavailable => {
                        Self::maybe_done(because)
                    }
                    _ => Self::nothing_done(because),
                }
            }
        }
    )*};
}

from_away! {
    ChatCopiesGetError { Unavailable }
        never { CopyAtWork CopyNotNow CopyUnfit AuditUnavailable }
    ChatCopiesAddError { CopyNotNow CopyUnfit Unavailable AuditUnavailable }
        never { CopyAtWork }
    ChatCopiesOpenError { CopyNotNow Unavailable AuditUnavailable }
        never { CopyAtWork CopyUnfit }
    ChatCopiesCloseError { CopyAtWork CopyNotNow Unavailable AuditUnavailable }
        never { CopyUnfit }
    ChatCopiesPackError { CopyNotNow CopyUnfit Unavailable }
        never { CopyAtWork AuditUnavailable }
    ChatCopiesDeleteError { CopyNotNow Unavailable AuditUnavailable }
        never { CopyAtWork CopyUnfit }
}

fn number<E>(trip: u64) -> Result<u32, Refused<E>> {
    u32::try_from(trip).map_err(|_| Refused::Shared(SharedRefusal::InvalidRequest))
}

impl ChatCopiesArea {
    pub fn not_set_up() -> Routes {
        Routes::new()
            .not_set_up::<ChatCopiesGet>()
            .not_set_up::<ChatCopiesAdd>()
            .not_set_up::<ChatCopiesOpen>()
            .not_set_up::<ChatCopiesClose>()
            .not_set_up::<ChatCopiesPack>()
            .not_set_up::<ChatCopiesDelete>()
    }

    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<ChatCopiesGet, _>(&area)
            .on::<ChatCopiesAdd, _>(&area)
            .on::<ChatCopiesOpen, _>(&area)
            .on::<ChatCopiesClose, _>(&area)
            .on::<ChatCopiesPack, _>(&area)
            .on::<ChatCopiesDelete, _>(&area)
    }

    async fn admit(&self, chat: &str, caller: &Caller) -> Result<(), AwayError> {
        if self.copies.may_change(chat, &asker(caller)).await? {
            return Ok(());
        }
        Err(AwayError::NoSession)
    }
}

fn told<T, E: From<AwayError>>(what: &str, chat: &str, done: Result<T, AwayError>) -> Result<T, E> {
    done.map_err(|error| {
        logged(what, chat, &error);
        error.into()
    })
}

#[async_trait]
impl Handle<ChatCopiesGet> for ChatCopiesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ChatCopiesGetParams,
    ) -> Result<ChatCopy, Refused<ChatCopiesGetError>> {
        let chat = chat_of("get", &params.session_id)?;
        let state = async {
            if self.copies.may_change(&chat, &asker(caller)).await? {
                self.copies.state(&chat).await
            } else {
                Ok(self.copies.none().await)
            }
        };
        told("get", &chat, state.await)
    }
}

#[async_trait]
impl Handle<ChatCopiesAdd> for ChatCopiesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ChatCopiesAddParams,
    ) -> Result<EmptyResult, Refused<ChatCopiesAddError>> {
        let chat = chat_of(&params.request_id, &params.session_id)?;
        let ask = AddCopy {
            chat: chat.clone(),
            trip: number(params.trip)?,
            project: params.project_id,
            card: params.card.into(),
        };
        let added = async {
            self.admit(&chat, caller).await?;
            self.copies.add(&ask, caller.principal().as_str()).await
        };
        told("add", &chat, added.await).map(|()| EmptyResult {})
    }
}

#[async_trait]
impl Handle<ChatCopiesOpen> for ChatCopiesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ChatCopiesOpenParams,
    ) -> Result<EmptyResult, Refused<ChatCopiesOpenError>> {
        let chat = chat_of(&params.request_id, &params.session_id)?;
        let trip = number(params.trip)?;
        let opened = async {
            self.admit(&chat, caller).await?;
            let who = caller.principal().as_str();
            self.copies.open(&chat, trip, who).await
        };
        told("open", &chat, opened.await).map(|()| EmptyResult {})
    }
}

#[async_trait]
impl Handle<ChatCopiesClose> for ChatCopiesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ChatCopiesCloseParams,
    ) -> Result<EmptyResult, Refused<ChatCopiesCloseError>> {
        let chat = chat_of(&params.request_id, &params.session_id)?;
        let trip = number(params.trip)?;
        let closed = async {
            self.admit(&chat, caller).await?;
            let who = caller.principal().as_str();
            self.copies.close(&chat, trip, who).await
        };
        told("close", &chat, closed.await).map(|()| EmptyResult {})
    }
}

#[async_trait]
impl Handle<ChatCopiesPack> for ChatCopiesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ChatCopiesPackParams,
    ) -> Result<ChatCopiesPackResult, Refused<ChatCopiesPackError>> {
        let chat = chat_of(&params.request_id, &params.session_id)?;
        let trip = number(params.trip)?;
        let packed = async {
            self.admit(&chat, caller).await?;
            self.copies.pack(&chat, trip).await
        };
        told("pack", &chat, packed.await).map(|card| ChatCopiesPackResult { card: card.into() })
    }
}

#[async_trait]
impl Handle<ChatCopiesDelete> for ChatCopiesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ChatCopiesDeleteParams,
    ) -> Result<EmptyResult, Refused<ChatCopiesDeleteError>> {
        let chat = chat_of(&params.request_id, &params.session_id)?;
        let forgotten = async {
            if !self.copies.may_forget(&chat, &asker(caller)).await? {
                return Err(AwayError::NoSession);
            }
            let who = caller.principal().as_str();
            self.copies.forget(&chat, who).await
        };
        told("forget", &chat, forgotten.await).map(|()| EmptyResult {})
    }
}
