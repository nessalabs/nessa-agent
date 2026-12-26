use super::{asker, chat_of, logged};
use crate::{
    application::ChatMoves,
    domain::{AwayError, ChatRecord, ChatRuns},
};
use async_trait::async_trait;
use nessa_away_core::Work;
use nessa_contract_machines::{
    methods::{ChatPlacesList, ChatPlacesListError, ChatPlacesMove, ChatPlacesMoveError},
    shapes::{ChatPlace, ChatPlaceList, ChatPlacesMoveParams, ChatPlacesMoveResult, ChatWork},
};
use nessa_gateway_frame::{reason, Caller, Handle, Refused, Routes};
use nessa_product_values::{NoParams, SharedRefusal};
use std::sync::Arc;

const LISTED: usize = 500;

pub struct ChatPlacesArea {
    pub moves: Arc<ChatMoves>,
}

fn shown(record: ChatRecord) -> Option<ChatPlace> {
    let ChatRuns::Ours { place, machine } = record.runs else {
        return None;
    };
    let work = match place.work() {
        Work::Home => ChatWork::Here,
        Work::Going => ChatWork::Going,
        Work::There if !record.opened => ChatWork::Going,
        Work::There => ChatWork::There,
        Work::Returning => ChatWork::Returning,
    };
    Some(ChatPlace {
        session_id: record.chat,
        work,
        box_id: (work != ChatWork::Here).then_some(machine),
        trouble: record.trouble,
        told: record.told,
    })
}

impl ChatPlacesArea {
    pub fn not_set_up() -> Routes {
        Routes::new()
            .not_set_up::<ChatPlacesList>()
            .not_set_up::<ChatPlacesMove>()
    }

    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<ChatPlacesList, _>(&area)
            .on::<ChatPlacesMove, _>(&area)
    }

    fn place(&self, chat: &str) -> Result<Option<ChatPlace>, AwayError> {
        Ok(self.moves.read(chat)?.and_then(shown))
    }

    async fn moved(&self, chat: &str, to: Option<&str>, who: &str) -> Result<(), AwayError> {
        let now = self.place(chat)?;
        let is_here = now.as_ref().is_none_or(|now| now.work == ChatWork::Here);
        let Some(to) = to else {
            if !is_here {
                self.moves.come_home(chat, who).await?;
            }
            return Ok(());
        };
        let is_on_its_way = now.is_some_and(|now| {
            now.box_id.as_deref() == Some(to) && now.work != ChatWork::Returning
        });
        if !is_on_its_way {
            self.moves.leave(chat, to, who).await?;
        }
        Ok(())
    }
}

#[async_trait]
impl Handle<ChatPlacesList> for ChatPlacesArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<ChatPlaceList, Refused<ChatPlacesListError>> {
        let unavailable = |error: AwayError| {
            tracing::warn!(%error, "where chats run can't be read");
            Refused::Shared(SharedRefusal::Unavailable)
        };
        let (records, unreadable) = self.moves.list().map_err(unavailable)?;
        let mut items = Vec::new();
        let mut complete = unreadable.is_empty();
        for record in records {
            let chat = record.chat.clone();
            let Some(place) = shown(record) else {
                continue;
            };
            match self.moves.may_move(&chat, &asker(caller)).await {
                Ok(true) => {}
                Ok(false) => continue,
                Err(error) => {
                    logged("list", &chat, &error);
                    complete = false;
                    continue;
                }
            }
            if items.len() == LISTED {
                complete = false;
                break;
            }
            items.push(place);
        }
        items.sort_by(|a, b| a.session_id.cmp(&b.session_id));
        Ok(ChatPlaceList { items, complete })
    }
}

#[async_trait]
impl Handle<ChatPlacesMove> for ChatPlacesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ChatPlacesMoveParams,
    ) -> Result<ChatPlacesMoveResult, Refused<ChatPlacesMoveError>> {
        let chat = chat_of(&params.request_id, &params.session_id)?;
        let unavailable = || Refused::Shared(SharedRefusal::Unavailable);
        match self.moves.may_move(&chat, &asker(caller)).await {
            Ok(true) => {}
            Ok(false) => {
                return Err(Refused::nothing_done(reason!(
                    ChatPlacesMoveError,
                    SessionNotFound
                )))
            }
            Err(error) => {
                logged("move", &chat, &error);
                return Err(unavailable());
            }
        }
        let who = caller.principal().as_str();
        let moved = self.moved(&chat, params.box_id.as_deref(), who).await;
        let stays = match moved {
            Ok(()) => None,
            Err(error) => {
                logged("move", &chat, &error);
                match error {
                    AwayError::Unrecorded(_) => {
                        return Err(Refused::maybe_done(reason!(
                            ChatPlacesMoveError,
                            AuditUnavailable
                        )))
                    }
                    AwayError::Record(_) => {
                        return Err(Refused::UnknownShared(SharedRefusal::Unavailable))
                    }
                    stays => Some(stays.to_string()),
                }
            }
        };
        let place = self
            .place(&chat)
            .map_err(|_| Refused::UnknownShared(SharedRefusal::Unavailable))?;
        Ok(ChatPlacesMoveResult { place, stays })
    }
}
