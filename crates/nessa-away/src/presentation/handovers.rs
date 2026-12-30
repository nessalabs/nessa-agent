use super::{asker, chat_of};
use crate::{
    application::{Asks, Handovers, Received},
    domain::{AwayError, ChatRecord, ChatRuns, HandedChat, Seat, Wish},
};
use async_trait::async_trait;
use nessa_contract_machines::{
    events::HANDOVERS_LIST_CHANGED,
    methods::{
        HandoversAccept, HandoversAcceptError, HandoversDecline, HandoversDeclineError,
        HandoversEnd, HandoversEndError, HandoversList, HandoversListAsks, HandoversListAsksError,
        HandoversListError, HandoversStart, HandoversStartError,
    },
    shapes::{
        Handover, HandoverAsk, HandoverAskList, HandoverList, HandoverResult, HandoverSide,
        HandoverStage, HandoverWish, HandoversAcceptParams, HandoversDeclineParams,
        HandoversEndParams, HandoversStartParams,
    },
};
use nessa_gateway_frame::{
    fit, reason, Caller, ChangeWatchers, Handle, OnConnection, Opened, Refused, Routes, UntilItEnds,
};
use nessa_product_values::{NoParams, SharedRefusal};
use nessa_protocol::protocol::LISTED_ROOM_BYTES;
use std::sync::Arc;

const LISTED: usize = 500;
const LISTED_ASKS: usize = 100;
const LONGEST_REQUEST: usize = 256;

pub struct HandoversArea {
    handovers: Arc<Handovers>,
    watchers: Arc<ChangeWatchers>,
}

fn logged(what: &str, chat: &str, error: &AwayError) {
    let error = error.word();
    tracing::warn!(chat, what, error, "a handover was refused");
}

fn given(handed: &HandedChat) -> HandoverStage {
    if handed.giver.wish() != Wish::Nothing || handed.came_back.is_some() {
        HandoverStage::Returning
    } else if handed.is_theirs {
        HandoverStage::Theirs
    } else {
        HandoverStage::Asked
    }
}

fn shown(record: ChatRecord) -> Option<Handover> {
    let (side, stage, between) = match record.runs {
        ChatRuns::HandedTo(handed) => (HandoverSide::Given, given(&handed), handed.between),
        ChatRuns::Received(received) => {
            let stage = match received.seat {
                Seat::Held => HandoverStage::Arriving,
                Seat::Open => HandoverStage::Here,
                Seat::Returning => HandoverStage::Returning,
                Seat::Shut => HandoverStage::Over,
            };
            (HandoverSide::Received, stage, received.between)
        }
        ChatRuns::Ours { .. } | ChatRuns::Visits(_) => return None,
    };
    Some(Handover {
        session_id: record.chat,
        side,
        stage,
        username: between.name,
        trouble: record.trouble,
        told: record.told,
    })
}

fn asked(ask: Asks) -> HandoverAsk {
    HandoverAsk {
        invitation_id: ask.between.invitation,
        username: ask.between.name,
        title: (!ask.title.is_empty()).then_some(ask.title),
        bytes: ask.bytes,
        asked_at_ms: ask.since_ms,
    }
}

pub(super) fn is_request<E>(request: &str) -> Result<(), Refused<E>> {
    if (1..=LONGEST_REQUEST).contains(&request.len()) {
        Ok(())
    } else {
        Err(Refused::Shared(SharedRefusal::InvalidRequest))
    }
}

enum Went<T> {
    On(T),
    Stays(String),
    Unrecorded,
    Unknown,
}

fn went<T>(what: &str, chat: &str, result: Result<T, AwayError>) -> Went<T> {
    let error = match result {
        Ok(done) => return Went::On(done),
        Err(error) => error,
    };
    logged(what, chat, &error);
    match error {
        AwayError::Unrecorded(_) => Went::Unrecorded,
        AwayError::Record(_) => Went::Unknown,
        stays => Went::Stays(stays.to_string()),
    }
}

impl HandoversArea {
    pub fn not_set_up() -> Routes {
        Routes::new()
            .not_set_up::<HandoversList>()
            .not_set_up::<HandoversListAsks>()
            .not_set_up::<HandoversStart>()
            .not_set_up::<HandoversAccept>()
            .not_set_up::<HandoversDecline>()
            .not_set_up::<HandoversEnd>()
    }

    pub fn new(handovers: Arc<Handovers>) -> Arc<Self> {
        let watchers = Arc::new(ChangeWatchers::new(HANDOVERS_LIST_CHANGED));
        let told = watchers.clone();
        handovers.on_change(move || told.notify());
        Arc::new(Self {
            handovers,
            watchers,
        })
    }

    pub fn routes(self: &Arc<Self>) -> Routes {
        Routes::new()
            .on::<HandoversList, _>(self)
            .on::<HandoversListAsks, _>(self)
            .on::<HandoversStart, _>(self)
            .on::<HandoversAccept, _>(self)
            .on::<HandoversDecline, _>(self)
            .on::<HandoversEnd, _>(self)
    }

    fn stands(&self, chat: &str) -> Result<Option<Handover>, AwayError> {
        Ok(self.handovers.read(chat)?.and_then(shown))
    }

    fn result<E>(&self, chat: &str, stays: Option<String>) -> Result<HandoverResult, Refused<E>> {
        let handover = self
            .stands(chat)
            .map_err(|_| Refused::UnknownShared(SharedRefusal::Unavailable))?;
        Ok(HandoverResult { handover, stays })
    }

    async fn may_hand<E>(&self, caller: &Caller, chat: &str) -> Result<bool, Refused<E>> {
        self.handovers
            .may_hand(chat, &asker(caller))
            .await
            .map_err(|error| {
                logged("hand over", chat, &error);
                Refused::Shared(SharedRefusal::Unavailable)
            })
    }
}

impl OnConnection for HandoversArea {
    fn opened(&self, connection: Opened) -> UntilItEnds {
        self.watchers.opened(connection)
    }
}

#[async_trait]
impl Handle<HandoversList> for HandoversArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<HandoverList, Refused<HandoversListError>> {
        self.watchers.watch(caller.connection());
        let (records, unreadable) = self.handovers.list().map_err(|error| {
            let error = error.word();
            tracing::warn!(error, "what was handed over can't be read");
            Refused::Shared(SharedRefusal::Unavailable)
        })?;
        let mut items = Vec::new();
        for item in records.into_iter().filter_map(shown) {
            match self
                .handovers
                .may_hand(&item.session_id, &asker(caller))
                .await
            {
                Ok(true) => items.push(item),
                Ok(false) => {}
                Err(error) => {
                    logged("list", &item.session_id, &error);
                    return Err(Refused::Shared(SharedRefusal::Unavailable));
                }
            }
        }
        items.sort_by(|a, b| {
            let is_over = |item: &Handover| item.stage == HandoverStage::Over;
            (is_over(a), &a.session_id).cmp(&(is_over(b), &b.session_id))
        });
        let (items, all_fit) = fit(items, LISTED, LISTED_ROOM_BYTES);
        let complete = unreadable.is_empty() && all_fit;
        Ok(HandoverList { items, complete })
    }
}

#[async_trait]
impl Handle<HandoversListAsks> for HandoversArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<HandoverAskList, Refused<HandoversListAsksError>> {
        self.watchers.watch(caller.connection());
        let (received, trouble) = match self.handovers.received().await {
            Ok(asks) => (asks, None),
            Err(error) => {
                tracing::warn!(error = error.word(), "the invitations can't be read");
                let nothing = Received {
                    items: Vec::new(),
                    is_whole: false,
                };
                (nothing, Some(error.to_string()))
            }
        };
        let mut asks = received.items;
        asks.sort_by_key(|ask| ask.since_ms);
        let items = asks.into_iter().map(asked).collect();
        let (items, all_fit) = fit(items, LISTED_ASKS, LISTED_ROOM_BYTES);
        let complete = received.is_whole && all_fit;
        Ok(HandoverAskList {
            items,
            complete,
            trouble,
        })
    }
}

#[async_trait]
impl Handle<HandoversStart> for HandoversArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: HandoversStartParams,
    ) -> Result<HandoverResult, Refused<HandoversStartError>> {
        let chat = chat_of(&params.request_id, &params.session_id)?;
        if !self.may_hand(caller, &chat).await? {
            let nothing = reason!(HandoversStartError, SessionNotFound);
            return Err(Refused::nothing_done(nothing));
        }
        let who = caller.principal().as_str();
        let started = self.handovers.hand_off(&chat, &params.username, who).await;
        match went("hand off", &chat, started) {
            Went::On(_) => self.result(&chat, None),
            Went::Stays(why) => self.result(&chat, Some(why)),
            Went::Unrecorded => {
                let unrecorded = reason!(HandoversStartError, AuditUnavailable);
                Err(Refused::maybe_done(unrecorded))
            }
            Went::Unknown => Err(Refused::UnknownShared(SharedRefusal::Unavailable)),
        }
    }
}

#[async_trait]
impl Handle<HandoversAccept> for HandoversArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: HandoversAcceptParams,
    ) -> Result<HandoverResult, Refused<HandoversAcceptError>> {
        is_request(&params.request_id)?;
        let id = params.invitation_id.as_str();
        let project = params.project_id.as_deref();
        let accepted = self.handovers.accept(id, project, &asker(caller)).await;
        match went("accept", id, accepted) {
            Went::On(record) => Ok(HandoverResult {
                handover: shown(record),
                stays: None,
            }),
            Went::Stays(why) => match Handovers::chat_of(id) {
                Ok(chat) if self.may_hand(caller, &chat).await? => self.result(&chat, Some(why)),
                Ok(_) => Ok(HandoverResult {
                    handover: None,
                    stays: Some(why),
                }),
                Err(_) => Err(Refused::Shared(SharedRefusal::InvalidRequest)),
            },
            Went::Unrecorded => {
                let unrecorded = reason!(HandoversAcceptError, AuditUnavailable);
                Err(Refused::maybe_done(unrecorded))
            }
            Went::Unknown => Err(Refused::UnknownShared(SharedRefusal::Unavailable)),
        }
    }
}

#[async_trait]
impl Handle<HandoversDecline> for HandoversArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: HandoversDeclineParams,
    ) -> Result<HandoverResult, Refused<HandoversDeclineError>> {
        is_request(&params.request_id)?;
        let (id, who) = (params.invitation_id.as_str(), caller.principal().as_str());
        let stays = match went("decline", id, self.handovers.decline(id, who).await) {
            Went::On(()) => None,
            Went::Stays(why) => Some(why),
            Went::Unrecorded => {
                let unrecorded = reason!(HandoversDeclineError, AuditUnavailable);
                return Err(Refused::maybe_done(unrecorded));
            }
            Went::Unknown => return Err(Refused::UnknownShared(SharedRefusal::Unavailable)),
        };
        Ok(HandoverResult {
            handover: None,
            stays,
        })
    }
}

#[async_trait]
impl Handle<HandoversEnd> for HandoversArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: HandoversEndParams,
    ) -> Result<HandoverResult, Refused<HandoversEndError>> {
        let chat = chat_of(&params.request_id, &params.session_id)?;
        if !self.may_hand(caller, &chat).await? {
            let nothing = reason!(HandoversEndError, SessionNotFound);
            return Err(Refused::nothing_done(nothing));
        }
        let who = caller.principal().as_str();
        let ended = match params.wish {
            HandoverWish::Cancel => self.handovers.wishes(&chat, Wish::Cancel, who).await,
            HandoverWish::TakeBack => self.handovers.wishes(&chat, Wish::TakeBack, who).await,
            HandoverWish::HandBack => self.handovers.hand_back(&chat, who).await,
        };
        match went("end", &chat, ended) {
            Went::On(()) => self.result(&chat, None),
            Went::Stays(why) => self.result(&chat, Some(why)),
            Went::Unrecorded => {
                let unrecorded = reason!(HandoversEndError, AuditUnavailable);
                Err(Refused::maybe_done(unrecorded))
            }
            Went::Unknown => Err(Refused::UnknownShared(SharedRefusal::Unavailable)),
        }
    }
}
