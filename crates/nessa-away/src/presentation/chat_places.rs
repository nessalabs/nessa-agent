use super::{asker, chat_of, logged};
use crate::{
    application::{ChatMoves, FolderRuns},
    domain::{AwayError, ChatRecord, ChatRuns},
};
use async_trait::async_trait;
use nessa_away_core::Work;
use nessa_contract_machines::{
    methods::{
        SessionPlacesList, SessionPlacesListError, SessionPlacesMove, SessionPlacesMoveError,
    },
    shapes::{
        SessionFolderAsk, SessionPlace, SessionPlaceList, SessionPlacesMoveParams,
        SessionPlacesMoveResult, SessionWork,
    },
};
use nessa_gateway_frame::{fit, reason, Caller, Handle, Refused, Routes};
use nessa_product_values::{NoParams, SharedRefusal};
use nessa_protocol::protocol::LISTED_ROOM_BYTES;
use std::sync::Arc;

const LISTED: usize = 500;

pub struct ChatPlacesArea {
    pub moves: Arc<ChatMoves>,
    pub folders: Arc<FolderRuns>,
}

fn shown(record: ChatRecord) -> Option<SessionPlace> {
    let ChatRuns::Ours { place, machine } = record.runs else {
        return None;
    };
    let work = match place.work() {
        Work::Home => SessionWork::Here,
        Work::Going => SessionWork::Going,
        Work::There if !record.opened => SessionWork::Going,
        Work::There => SessionWork::There,
        Work::Returning => SessionWork::Returning,
    };
    Some(SessionPlace {
        session_id: record.chat,
        work,
        box_id: (work != SessionWork::Here).then_some(machine),
        trouble: record.trouble,
        told: record.told,
        folder_ask: None,
    })
}

impl ChatPlacesArea {
    pub fn not_set_up() -> Routes {
        Routes::new()
            .not_set_up::<SessionPlacesList>()
            .not_set_up::<SessionPlacesMove>()
    }

    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<SessionPlacesList, _>(&area)
            .on::<SessionPlacesMove, _>(&area)
    }

    fn shown(&self, record: ChatRecord) -> Option<SessionPlace> {
        let ask = self.folders.asks(&record.chat);
        let folder_ask = ask.map(|ask| SessionFolderAsk {
            ask_id: ask.id,
            path: ask.path,
            why: ask.why,
        });
        shown(record).map(|place| SessionPlace {
            folder_ask,
            ..place
        })
    }

    fn place(&self, chat: &str) -> Result<Option<SessionPlace>, AwayError> {
        Ok(self.moves.read(chat)?.and_then(|record| self.shown(record)))
    }

    async fn moved(&self, chat: &str, to: Option<&str>, who: &str) -> Result<(), AwayError> {
        let now = self.place(chat)?;
        let is_here = now.as_ref().is_none_or(|now| now.work == SessionWork::Here);
        let Some(to) = to else {
            if !is_here {
                self.moves.come_home(chat, who).await?;
            }
            return Ok(());
        };
        let is_on_its_way = now.is_some_and(|now| {
            now.box_id.as_deref() == Some(to) && now.work != SessionWork::Returning
        });
        if !is_on_its_way {
            self.moves.leave(chat, to, who).await?;
        }
        Ok(())
    }
}

#[async_trait]
impl Handle<SessionPlacesList> for ChatPlacesArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<SessionPlaceList, Refused<SessionPlacesListError>> {
        let unavailable = |error: AwayError| {
            tracing::warn!(%error, "where chats run can't be read");
            Refused::Shared(SharedRefusal::Unavailable)
        };
        let (records, unreadable) = self.moves.list().map_err(unavailable)?;
        let mut items = Vec::new();
        let mut complete = unreadable.is_empty();
        for record in records {
            let chat = record.chat.clone();
            let Some(place) = self.shown(record) else {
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
            items.push(place);
        }
        if !items.is_empty() {
            self.folders.notice();
        }
        items.sort_by_key(|item: &SessionPlace| {
            let is_here = item.work == SessionWork::Here;
            (is_here, item.session_id.clone())
        });
        let (items, all_fit) = fit(items, LISTED, LISTED_ROOM_BYTES);
        let complete = complete && all_fit;
        Ok(SessionPlaceList { items, complete })
    }
}

#[async_trait]
impl Handle<SessionPlacesMove> for ChatPlacesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionPlacesMoveParams,
    ) -> Result<SessionPlacesMoveResult, Refused<SessionPlacesMoveError>> {
        let chat = chat_of(&params.request_id, &params.session_id)?;
        let unavailable = || Refused::Shared(SharedRefusal::Unavailable);
        match self.moves.may_move(&chat, &asker(caller)).await {
            Ok(true) => {}
            Ok(false) => {
                return Err(Refused::nothing_done(reason!(
                    SessionPlacesMoveError,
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
                            SessionPlacesMoveError,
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
        Ok(SessionPlacesMoveResult { place, stays })
    }
}
