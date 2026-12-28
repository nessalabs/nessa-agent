use async_trait::async_trait;
use nessa_contract_sessions::methods::{
    AttachmentsRead, SessionsGet, SessionsGetActiveTurn, SessionsGetEarlier, SessionsGetIdentity,
    SessionsGetTranscript, SessionsList, SessionsListAll, SessionsSearchTranscript,
};
use nessa_contract_sessions::shapes::{
    AttachmentsReadParams, SessionsGetActiveTurnResult, SessionsGetEarlierParams,
    SessionsGetIdentityParams, SessionsGetParams, SessionsGetTranscriptParams,
    SessionsListAllParams, SessionsListParams, SessionsSearchTranscriptParams,
};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::{Method, ReadBack, SharedRefusal};
use nessa_projection::transcript::TranscriptPage;
use nessa_session_view::domain::ConversationId;
use serde::{de::DeserializeOwned, Serialize};

use super::{bounds, Pages, ReadingArea};
use crate::door::{this_request, NotOpened, Opened, Shut};
use crate::refusals::refused;

type Answer<M> = Result<<M as Method>::Answer, Refused<<M as Method>::Error>>;

fn invalid<E>() -> Refused<E> {
    Refused::Shared(SharedRefusal::InvalidRequest)
}

fn named<E>(chat: &str) -> Result<ConversationId, Refused<E>> {
    ConversationId::new(chat).map_err(|_| invalid())
}

fn shut<E: ReadBack>(shut: Shut) -> Refused<E> {
    NotOpened::Shut(shut).told()
}

fn as_answered<T: DeserializeOwned, E>(read: &impl Serialize) -> Result<T, Refused<E>> {
    serde_json::to_value(read)
        .and_then(serde_json::from_value)
        .map_err(|_| Refused::Shared(SharedRefusal::Unavailable))
}

fn asking(caller: &Caller, chat: ConversationId) -> Opened {
    Opened {
        chat,
        acting: this_request(caller),
    }
}

impl ReadingArea {
    async fn readable<E: ReadBack>(
        &self,
        caller: &Caller,
        chat: &str,
    ) -> Result<Opened, Refused<E>> {
        let chat = named(chat)?;
        self.door.may_read(caller, &chat).await.map_err(shut)?;
        Ok(asking(caller, chat))
    }

    async fn pages<E: ReadBack>(
        &self,
        caller: &Caller,
        chat: &str,
        pages: Pages,
    ) -> Result<TranscriptPage, Refused<E>> {
        let chat = self.readable(caller, chat).await?;
        self.history.transcript(chat, pages).await.map_err(refused)
    }

    async fn sees(&self, caller: &Caller, chat: &str) -> bool {
        match ConversationId::new(chat) {
            Ok(chat) => self.door.may_read(caller, &chat).await.is_ok(),
            Err(_) => false,
        }
    }
}

#[async_trait]
impl Handle<SessionsGet> for ReadingArea {
    async fn handle(&self, caller: &Caller, params: SessionsGetParams) -> Answer<SessionsGet> {
        let chat = named(&params.session_id)?;
        let read = self.views.read(caller, &chat).await;
        read.map_err(super::Unread::told)
    }
}

#[async_trait]
impl Handle<SessionsGetEarlier> for ReadingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionsGetEarlierParams,
    ) -> Answer<SessionsGetEarlier> {
        let chat = named(&params.session_id)?;
        let between = bounds::between(params).map_err(|_| invalid())?;
        let earlier = self.views.earlier(caller, &chat, between).await;
        as_answered(&earlier.map_err(super::Unread::told)?)
    }
}

#[async_trait]
impl Handle<SessionsGetActiveTurn> for ReadingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionsGetParams,
    ) -> Answer<SessionsGetActiveTurn> {
        let chat = named(&params.session_id)?;
        self.views.may_watch(caller, &chat).await.map_err(shut)?;
        let turn = self.history.turn_now(asking(caller, chat)).await;
        Ok(SessionsGetActiveTurnResult {
            session_id: params.session_id,
            turn_id: turn.map_err(refused)?,
        })
    }
}

#[async_trait]
impl Handle<SessionsList> for ReadingArea {
    async fn handle(&self, caller: &Caller, params: SessionsListParams) -> Answer<SessionsList> {
        let archived = params.archived.unwrap_or(false);
        let listed = self.views.list(caller, archived).await;
        listed.map_err(super::Unread::told)
    }
}

#[async_trait]
impl Handle<SessionsListAll> for ReadingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionsListAllParams,
    ) -> Answer<SessionsListAll> {
        let archived = params.archived.unwrap_or(false);
        let page = self.views.observe(caller, archived, params.after).await;
        page.map_err(super::Unread::told)
    }
}

#[async_trait]
impl Handle<SessionsGetIdentity> for ReadingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionsGetIdentityParams,
    ) -> Answer<SessionsGetIdentity> {
        let chat = self.readable(caller, &params.session_id).await?;
        let mut who = self.history.who(chat).await.map_err(refused)?;
        if let Some(parent) = who.delegated_by.take() {
            if self.sees(caller, &parent).await {
                who.delegated_by = Some(parent);
            }
        }
        for child in std::mem::take(&mut who.subagents) {
            if self.sees(caller, &child.session_id).await {
                who.subagents.push(child);
            }
        }
        Ok(who)
    }
}

#[async_trait]
impl Handle<SessionsGetTranscript> for ReadingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionsGetTranscriptParams,
    ) -> Answer<SessionsGetTranscript> {
        let pages = Pages {
            before: params.before,
            most: params.limit,
            tools: params.include_tools.unwrap_or(false),
            saying: None,
        };
        self.pages(caller, &params.session_id, pages).await
    }
}

#[async_trait]
impl Handle<SessionsSearchTranscript> for ReadingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionsSearchTranscriptParams,
    ) -> Answer<SessionsSearchTranscript> {
        let pages = Pages {
            before: params.before,
            most: params.limit,
            tools: true,
            saying: Some(params.query),
        };
        self.pages(caller, &params.session_id, pages).await
    }
}

#[async_trait]
impl Handle<AttachmentsRead> for ReadingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AttachmentsReadParams,
    ) -> Answer<AttachmentsRead> {
        let chat = named(&params.session_id)?;
        let may = self.views.may_open_files(caller, &chat).await;
        may.map_err(shut)?;
        let offset = params.offset.unwrap_or_default();
        let read = self
            .history
            .file(asking(caller, chat), params.attachment_id, offset)
            .await;
        read.map_err(refused)
    }
}
