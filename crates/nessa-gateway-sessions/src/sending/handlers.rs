use async_trait::async_trait;
use nessa_agent_ports::agent_execution::sessions::NoteDelivery;
use nessa_contract_sessions::methods::{
    SessionsAddNote, SessionsCreate, SessionsFork, SessionsGetNote, SessionsGetReceipt,
    SessionsSend, SessionsSetProfile, SessionsSteer, TurnsStop,
};
use nessa_contract_sessions::shapes::{
    SessionCommandOperation, SessionCreateResult, SessionMessageDelivery,
    SessionReceipt as WireReceipt, SessionSendParams, SessionsAddNoteParams, SessionsCreateParams,
    SessionsForkParams, SessionsGetNoteParams, SessionsGetReceiptParams, SessionsSetProfileParams,
    TurnsStopParams,
};
use nessa_conversation::application::{RequestedConversation, RulePrincipal, SubmissionMode};
use nessa_conversation::domain::ProfileId;
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::shapes::SessionMutationResult;
use nessa_product_values::{Method, ReadBack, SharedRefusal};
use nessa_session_view::domain::{ConversationId, ConversationTitle};

use super::message::{self, Malformed};
use super::{receipts, Fork, SendingArea, SentTurn};
use crate::door::{command, Commanded, NotOpened, Shut};
use crate::refusals::refused;

type Answer<M> = Result<<M as Method>::Answer, Refused<<M as Method>::Error>>;

fn malformed<E>(_: Malformed) -> Refused<E> {
    Refused::Shared(SharedRefusal::InvalidRequest)
}

fn shut<E: ReadBack>(shut: Shut) -> Refused<E> {
    NotOpened::Shut(shut).told()
}

impl SendingArea {
    async fn commanded<M: Method>(
        &self,
        caller: &Caller,
        chat: &str,
        request_id: &str,
    ) -> Result<Commanded, Refused<M::Error>>
    where
        M::Error: ReadBack,
    {
        command::<M>(self.door.as_ref(), caller, chat, request_id)
            .await
            .map_err(NotOpened::told)
    }

    async fn may_start(
        &self,
        caller: &Caller,
        call: &'static str,
        wanted: &RequestedConversation,
    ) -> Result<(), SharedRefusal> {
        if wanted.starts_with.is_none() {
            return Ok(());
        }
        let saved = self.saved.as_ref().ok_or(SharedRefusal::NotSupported)?;
        saved.may_start(caller, call).await
    }

    async fn may_remember(&self, caller: &Caller) -> bool {
        matches!(self.standings.of(caller).await, Ok(RulePrincipal::Owner))
    }

    async fn submit<M: Method>(
        &self,
        caller: &Caller,
        params: SessionSendParams,
        mode: SubmissionMode,
    ) -> Result<WireReceipt, Refused<M::Error>>
    where
        M::Error: ReadBack,
    {
        let by = self
            .commanded::<M>(caller, &params.session_id, &params.request_id)
            .await?;
        let id = params.turn_id.clone();
        let request = params.request_id.clone();
        let queued =
            matches!(mode, SubmissionMode::Queue).then(|| self.times.asked_now(&by.chat.chat, &id));
        let turn = SentTurn {
            offers_remember: self.may_remember(caller).await,
            message: message::sent(params, caller.client(), caller.connection().number())
                .map_err(malformed)?,
            id,
            mode,
            queued,
        };
        let chat = by.chat.chat.clone();
        let came = self.set_aside.came(caller).await;
        let submitted = self.turns.submit(by, turn).await.map_err(refused)?;
        if let Some(came) = came {
            self.set_aside.answered(caller, &chat, &request, came).await;
        }
        Ok(receipts::submitted(submitted))
    }
}

#[async_trait]
impl Handle<SessionsCreate> for SendingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionsCreateParams,
    ) -> Answer<SessionsCreate> {
        let id = params.session_id.clone();
        let chat = self
            .commanded::<SessionsCreate>(caller, &id, &params.request_id)
            .await?
            .chat;
        let wanted = message::wanted(params).map_err(malformed)?;
        self.may_start(caller, SessionsCreate::NAME, &wanted)
            .await
            .map_err(Refused::Shared)?;
        self.chats.create(chat, wanted).await.map_err(refused)?;
        Ok(SessionCreateResult { session_id: id })
    }
}

#[async_trait]
impl Handle<SessionsFork> for SendingArea {
    async fn handle(&self, caller: &Caller, params: SessionsForkParams) -> Answer<SessionsFork> {
        let id = params.session_id;
        let chat = self
            .commanded::<SessionsFork>(caller, &id, &params.request_id)
            .await?
            .chat;
        let source = ConversationId::new(&params.source_session_id);
        let source = source.map_err(|_| Refused::Shared(SharedRefusal::InvalidRequest))?;
        self.door.may_read(caller, &source).await.map_err(shut)?;
        let title = params.title.as_deref().map(ConversationTitle::new);
        let title = title
            .transpose()
            .map_err(|_| Refused::Shared(SharedRefusal::InvalidRequest))?;
        let of = Fork {
            source,
            title,
            side: params.side.unwrap_or(false),
        };
        self.chats.fork(chat, of).await.map_err(refused)?;
        Ok(SessionCreateResult { session_id: id })
    }
}

#[async_trait]
impl Handle<SessionsSetProfile> for SendingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionsSetProfileParams,
    ) -> Answer<SessionsSetProfile> {
        let request_id = params.request_id;
        let chat = self
            .commanded::<SessionsSetProfile>(caller, &params.session_id, &request_id)
            .await?
            .chat;
        let profile = ProfileId::new(params.profile_id)
            .ok_or(Refused::Shared(SharedRefusal::InvalidRequest))?;
        let _held = match &self.teams {
            Some(teams) => Some(
                teams
                    .hold(caller.credential())
                    .await
                    .map_err(|_| Refused::Shared(SharedRefusal::Unavailable))?,
            ),
            None => None,
        };
        let if_unbound = params.if_unbound.unwrap_or(false);
        let set = self.chats.set_profile(chat, profile, if_unbound).await;
        Ok(SessionMutationResult {
            request_id,
            applied: set.map_err(refused)?,
        })
    }
}

#[async_trait]
impl Handle<SessionsSend> for SendingArea {
    async fn handle(&self, caller: &Caller, params: SessionSendParams) -> Answer<SessionsSend> {
        self.submit::<SessionsSend>(caller, params, SubmissionMode::Queue)
            .await
    }
}

#[async_trait]
impl Handle<SessionsSteer> for SendingArea {
    async fn handle(&self, caller: &Caller, params: SessionSendParams) -> Answer<SessionsSteer> {
        self.submit::<SessionsSteer>(caller, params, SubmissionMode::Steer)
            .await
    }
}

#[async_trait]
impl Handle<TurnsStop> for SendingArea {
    async fn handle(&self, caller: &Caller, params: TurnsStopParams) -> Answer<TurnsStop> {
        let by = self
            .commanded::<TurnsStop>(caller, &params.session_id, &params.request_id)
            .await?;
        let stopped = self.turns.stop(by, params.turn_id).await;
        Ok(receipts::stopped(
            params.request_id,
            stopped.map_err(refused)?,
        ))
    }
}

#[async_trait]
impl Handle<SessionsGetReceipt> for SendingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionsGetReceiptParams,
    ) -> Answer<SessionsGetReceipt> {
        let request_id = params.of_request_id.clone();
        let by = self
            .commanded::<SessionsGetReceipt>(caller, &params.session_id, &request_id)
            .await?;
        let mode = match params.operation {
            SessionCommandOperation::Create => {
                let wanted = message::wanted_before(params).map_err(malformed)?;
                self.may_start(caller, SessionsGetReceipt::NAME, &wanted)
                    .await
                    .map_err(Refused::Shared)?;
                let created = self.chats.created(by.chat, wanted).await;
                return Ok(receipts::found_chat(request_id, created.map_err(refused)?));
            }
            SessionCommandOperation::Stop => None,
            SessionCommandOperation::Submit => Some(SubmissionMode::Queue),
            SessionCommandOperation::Steer => Some(SubmissionMode::Steer),
        };
        let turn = params.turn_id.clone().ok_or(Malformed);
        let found = match mode {
            None if message::asks_for_a_chat(&params) || message::says_something(&params) => {
                return Err(malformed(Malformed))
            }
            None => self.turns.stopped(by, turn.map_err(malformed)?).await,
            Some(mode) => {
                let message = message::looked_up(params).map_err(malformed)?;
                let turn = turn.map_err(malformed)?;
                self.turns.submitted(by, turn, message, mode).await
            }
        };
        Ok(receipts::found(request_id, found.map_err(refused)?))
    }
}

#[async_trait]
impl Handle<SessionsAddNote> for SendingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionsAddNoteParams,
    ) -> Answer<SessionsAddNote> {
        let by = self
            .commanded::<SessionsAddNote>(caller, &params.session_id, &params.request_id)
            .await?;
        let delivery = match params.delivery {
            SessionMessageDelivery::NextTurn => NoteDelivery::NextTurn,
            SessionMessageDelivery::RecordOnly => NoteDelivery::RecordOnly,
        };
        let left = self.notes.leave(by, params.text, delivery).await;
        Ok(receipts::left(params.request_id, left.map_err(refused)?))
    }
}

#[async_trait]
impl Handle<SessionsGetNote> for SendingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SessionsGetNoteParams,
    ) -> Answer<SessionsGetNote> {
        let request_id = params.of_request_id;
        let by = self
            .commanded::<SessionsGetNote>(caller, &params.session_id, &request_id)
            .await?;
        let left = self.notes.left(by).await.map_err(refused)?;
        Ok(receipts::found_note(request_id, left))
    }
}
