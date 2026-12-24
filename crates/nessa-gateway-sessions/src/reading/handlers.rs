use async_trait::async_trait;
use nessa_contract_sessions::methods::{
    ConversationList, ConversationObserve, ConversationPeek, ConversationRead,
    ConversationReadAttachment, ConversationReadEarlier, ConversationReadTranscript,
    ConversationSearchTranscript, ConversationWhoami,
};
use nessa_contract_sessions::shapes::{
    ConversationListParams, ConversationObserveParams, ConversationPeekResult,
    ConversationReadAttachmentParams, ConversationReadEarlierParams, ConversationReadParams,
    ConversationReadTranscriptParams, ConversationSearchTranscriptParams, ConversationWhoamiParams,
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
impl Handle<ConversationRead> for ReadingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationReadParams,
    ) -> Answer<ConversationRead> {
        let chat = named(&params.conversation_id)?;
        let read = self.views.read(caller, &chat).await;
        read.map_err(super::Unread::told)
    }
}

#[async_trait]
impl Handle<ConversationReadEarlier> for ReadingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationReadEarlierParams,
    ) -> Answer<ConversationReadEarlier> {
        let chat = named(&params.conversation_id)?;
        let between = bounds::between(params).map_err(|_| invalid())?;
        let earlier = self.views.earlier(caller, &chat, between).await;
        as_answered(&earlier.map_err(super::Unread::told)?)
    }
}

#[async_trait]
impl Handle<ConversationPeek> for ReadingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationReadParams,
    ) -> Answer<ConversationPeek> {
        let chat = named(&params.conversation_id)?;
        self.views.may_watch(caller, &chat).await.map_err(shut)?;
        let turn = self.history.turn_now(asking(caller, chat)).await;
        Ok(ConversationPeekResult {
            conversation_id: params.conversation_id,
            execution_id: turn.map_err(refused)?,
        })
    }
}

#[async_trait]
impl Handle<ConversationList> for ReadingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationListParams,
    ) -> Answer<ConversationList> {
        let archived = params.archived.unwrap_or(false);
        let listed = self.views.list(caller, archived).await;
        listed.map_err(super::Unread::told)
    }
}

#[async_trait]
impl Handle<ConversationObserve> for ReadingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationObserveParams,
    ) -> Answer<ConversationObserve> {
        let archived = params.archived.unwrap_or(false);
        let page = self.views.observe(caller, archived, params.cursor).await;
        page.map_err(super::Unread::told)
    }
}

#[async_trait]
impl Handle<ConversationWhoami> for ReadingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationWhoamiParams,
    ) -> Answer<ConversationWhoami> {
        let chat = self.readable(caller, &params.conversation_id).await?;
        let mut who = self.history.who(chat).await.map_err(refused)?;
        if let Some(parent) = who.delegated_by.take() {
            if self.sees(caller, &parent).await {
                who.delegated_by = Some(parent);
            }
        }
        for child in std::mem::take(&mut who.subagents) {
            if self.sees(caller, &child.conversation_id).await {
                who.subagents.push(child);
            }
        }
        as_answered(&who)
    }
}

#[async_trait]
impl Handle<ConversationReadTranscript> for ReadingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationReadTranscriptParams,
    ) -> Answer<ConversationReadTranscript> {
        let pages = Pages {
            before: params.before,
            most: params.limit,
            tools: params.include_tools.unwrap_or(false),
            saying: None,
        };
        as_answered(&self.pages(caller, &params.conversation_id, pages).await?)
    }
}

#[async_trait]
impl Handle<ConversationSearchTranscript> for ReadingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationSearchTranscriptParams,
    ) -> Answer<ConversationSearchTranscript> {
        let pages = Pages {
            before: params.before,
            most: params.limit,
            tools: true,
            saying: Some(params.query),
        };
        as_answered(&self.pages(caller, &params.conversation_id, pages).await?)
    }
}

#[async_trait]
impl Handle<ConversationReadAttachment> for ReadingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationReadAttachmentParams,
    ) -> Answer<ConversationReadAttachment> {
        let chat = named(&params.conversation_id)?;
        let may = self.views.may_open_files(caller, &chat).await;
        may.map_err(shut)?;
        let offset = params.offset.unwrap_or_default();
        let read = self
            .history
            .file(asking(caller, chat), params.attachment_id, offset)
            .await;
        as_answered(&read.map_err(refused)?)
    }
}
