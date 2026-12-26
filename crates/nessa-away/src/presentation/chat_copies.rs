use super::{asker, chat_of, logged};
use crate::{
    application::{AddCopy, ChatCopies},
    domain::AwayError,
};
use async_trait::async_trait;
use nessa_contract_machines::{
    methods::{
        SessionCopiesAdd, SessionCopiesAddError, SessionCopiesClose, SessionCopiesCloseError,
        SessionCopiesDelete, SessionCopiesDeleteError, SessionCopiesGet, SessionCopiesGetError,
        SessionCopiesOpen, SessionCopiesOpenError, SessionCopiesPack, SessionCopiesPackError,
    },
    shapes::{
        SessionCopiesAddParams, SessionCopiesCloseParams, SessionCopiesDeleteParams,
        SessionCopiesGetParams, SessionCopiesOpenParams, SessionCopiesPackParams,
        SessionCopiesPackResult, SessionCopy, SessionCopyErrorCode,
    },
};
use nessa_gateway_frame::{reason, Caller, Handle, Refused, Routes};
use nessa_product_values::{shapes::EmptyResult, SharedRefusal};
use std::sync::Arc;

pub struct ChatCopiesArea {
    pub copies: Arc<ChatCopies>,
}

fn code(error: &AwayError) -> SessionCopyErrorCode {
    match error {
        AwayError::AtWork | AwayError::Stays(_) => SessionCopyErrorCode::CopyAtWork,
        AwayError::History(_) => SessionCopyErrorCode::CopyUnfit,
        AwayError::Refused(_) | AwayError::NoSession => SessionCopyErrorCode::CopyNotNow,
        AwayError::Unrecorded(_) => SessionCopyErrorCode::AuditUnavailable,
        _ => SessionCopyErrorCode::Unavailable,
    }
}

macro_rules! from_away {
    ($($error:ident { $($code:ident)* } never { $($never:ident)* })*) => {$(
        impl From<AwayError> for Refused<$error> {
            fn from(error: AwayError) -> Self {
                let because = match code(&error) {
                    $(SessionCopyErrorCode::$code => reason!($error, $code),)*
                    $(SessionCopyErrorCode::$never => {
                        return Self::UnknownShared(SharedRefusal::Unavailable)
                    })*
                };
                match code(&error) {
                    SessionCopyErrorCode::Unavailable | SessionCopyErrorCode::AuditUnavailable => {
                        Self::maybe_done(because)
                    }
                    _ => Self::nothing_done(because),
                }
            }
        }
    )*};
}

from_away! {
    SessionCopiesGetError { Unavailable }
        never { CopyAtWork CopyNotNow CopyUnfit AuditUnavailable }
    SessionCopiesAddError { CopyNotNow CopyUnfit Unavailable AuditUnavailable }
        never { CopyAtWork }
    SessionCopiesOpenError { CopyNotNow Unavailable AuditUnavailable }
        never { CopyAtWork CopyUnfit }
    SessionCopiesCloseError { CopyAtWork CopyNotNow Unavailable AuditUnavailable }
        never { CopyUnfit }
    SessionCopiesPackError { CopyNotNow CopyUnfit Unavailable }
        never { CopyAtWork AuditUnavailable }
    SessionCopiesDeleteError { CopyNotNow Unavailable AuditUnavailable }
        never { CopyAtWork CopyUnfit }
}

fn number<E>(trip: u64) -> Result<u32, Refused<E>> {
    u32::try_from(trip).map_err(|_| Refused::Shared(SharedRefusal::InvalidRequest))
}

impl ChatCopiesArea {
    pub fn not_set_up() -> Routes {
        Routes::new()
            .not_set_up::<SessionCopiesGet>()
            .not_set_up::<SessionCopiesAdd>()
            .not_set_up::<SessionCopiesOpen>()
            .not_set_up::<SessionCopiesClose>()
            .not_set_up::<SessionCopiesPack>()
            .not_set_up::<SessionCopiesDelete>()
    }

    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<SessionCopiesGet, _>(&area)
            .on::<SessionCopiesAdd, _>(&area)
            .on::<SessionCopiesOpen, _>(&area)
            .on::<SessionCopiesClose, _>(&area)
            .on::<SessionCopiesPack, _>(&area)
            .on::<SessionCopiesDelete, _>(&area)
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
impl Handle<SessionCopiesGet> for ChatCopiesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionCopiesGetParams,
    ) -> Result<SessionCopy, Refused<SessionCopiesGetError>> {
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
impl Handle<SessionCopiesAdd> for ChatCopiesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionCopiesAddParams,
    ) -> Result<EmptyResult, Refused<SessionCopiesAddError>> {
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
impl Handle<SessionCopiesOpen> for ChatCopiesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionCopiesOpenParams,
    ) -> Result<EmptyResult, Refused<SessionCopiesOpenError>> {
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
impl Handle<SessionCopiesClose> for ChatCopiesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionCopiesCloseParams,
    ) -> Result<EmptyResult, Refused<SessionCopiesCloseError>> {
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
impl Handle<SessionCopiesPack> for ChatCopiesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionCopiesPackParams,
    ) -> Result<SessionCopiesPackResult, Refused<SessionCopiesPackError>> {
        let chat = chat_of(&params.request_id, &params.session_id)?;
        let trip = number(params.trip)?;
        let packed = async {
            self.admit(&chat, caller).await?;
            self.copies.pack(&chat, trip).await
        };
        told("pack", &chat, packed.await).map(|card| SessionCopiesPackResult { card: card.into() })
    }
}

#[async_trait]
impl Handle<SessionCopiesDelete> for ChatCopiesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionCopiesDeleteParams,
    ) -> Result<EmptyResult, Refused<SessionCopiesDeleteError>> {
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
