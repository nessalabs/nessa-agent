use async_trait::async_trait;
use nessa_agent_ports::agent_execution::sessions::NoteDelivery;
use nessa_contract_sessions::methods::{
    ConversationCreate, ConversationFork, ConversationMessage, ConversationMessageStatus,
    ConversationReceipt, ConversationSend, ConversationSetProfile, ConversationSteer,
    ConversationStop,
};
use nessa_contract_sessions::shapes::{
    ConversationCommandOperation, ConversationCreateParams, ConversationCreateResult,
    ConversationForkParams, ConversationMessageDelivery, ConversationMessageParams,
    ConversationMessageStatusParams, ConversationReceipt as WireReceipt, ConversationReceiptParams,
    ConversationSendParams, ConversationSetProfileParams, ConversationStopParams,
};
use nessa_conversation::application::{RulePrincipal, SubmissionMode};
use nessa_conversation::domain::ProfileId;
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::shapes::ConversationMutationResult;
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

    async fn may_remember(&self, caller: &Caller) -> bool {
        matches!(self.standings.of(caller).await, Ok(RulePrincipal::Owner))
            && self.phone.may_remember(caller).await.is_ok()
    }

    async fn submit<M: Method>(
        &self,
        caller: &Caller,
        params: ConversationSendParams,
        mode: SubmissionMode,
    ) -> Result<WireReceipt, Refused<M::Error>>
    where
        M::Error: ReadBack,
    {
        let by = self
            .commanded::<M>(caller, &params.conversation_id, &params.request_id)
            .await?;
        self.phone
            .may_link_files(caller, params.files.len())
            .await
            .map_err(shut)?;
        let id = params.execution_id.clone();
        let queued =
            matches!(mode, SubmissionMode::Queue).then(|| self.times.asked_now(&by.chat.chat, &id));
        let turn = SentTurn {
            offers_remember: self.may_remember(caller).await,
            message: message::sent(params, caller.client()).map_err(malformed)?,
            id,
            mode,
            queued,
        };
        let submitted = self.turns.submit(by, turn).await;
        Ok(receipts::submitted(submitted.map_err(refused)?))
    }
}

#[async_trait]
impl Handle<ConversationCreate> for SendingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationCreateParams,
    ) -> Answer<ConversationCreate> {
        let id = params.conversation_id.clone();
        let chat = self
            .commanded::<ConversationCreate>(caller, &id, &params.request_id)
            .await?
            .chat;
        let wanted = message::wanted(params).map_err(malformed)?;
        let project = wanted.channel.as_ref();
        let otherwise = self.chats.starts_in(&chat.acting, project).await;
        let otherwise = otherwise.map_err(refused)?;
        self.phone
            .may_start_in(caller, wanted.approval_mode, otherwise)
            .await
            .map_err(shut)?;
        self.chats.create(chat, wanted).await.map_err(refused)?;
        Ok(ConversationCreateResult {
            conversation_id: id,
        })
    }
}

#[async_trait]
impl Handle<ConversationFork> for SendingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationForkParams,
    ) -> Answer<ConversationFork> {
        let id = params.conversation_id;
        let chat = self
            .commanded::<ConversationFork>(caller, &id, &params.request_id)
            .await?
            .chat;
        let source = ConversationId::new(&params.source_conversation_id);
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
        Ok(ConversationCreateResult {
            conversation_id: id,
        })
    }
}

#[async_trait]
impl Handle<ConversationSetProfile> for SendingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationSetProfileParams,
    ) -> Answer<ConversationSetProfile> {
        let request_id = params.request_id;
        let chat = self
            .commanded::<ConversationSetProfile>(caller, &params.conversation_id, &request_id)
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
        Ok(ConversationMutationResult {
            request_id,
            applied: set.map_err(refused)?,
        })
    }
}

#[async_trait]
impl Handle<ConversationSend> for SendingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationSendParams,
    ) -> Answer<ConversationSend> {
        self.submit::<ConversationSend>(caller, params, SubmissionMode::Queue)
            .await
    }
}

#[async_trait]
impl Handle<ConversationSteer> for SendingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationSendParams,
    ) -> Answer<ConversationSteer> {
        self.submit::<ConversationSteer>(caller, params, SubmissionMode::Steer)
            .await
    }
}

#[async_trait]
impl Handle<ConversationStop> for SendingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationStopParams,
    ) -> Answer<ConversationStop> {
        let by = self
            .commanded::<ConversationStop>(caller, &params.conversation_id, &params.request_id)
            .await?;
        let stopped = self.turns.stop(by, params.execution_id).await;
        Ok(receipts::stopped(
            params.request_id,
            stopped.map_err(refused)?,
        ))
    }
}

#[async_trait]
impl Handle<ConversationReceipt> for SendingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationReceiptParams,
    ) -> Answer<ConversationReceipt> {
        let request_id = params.request_id.clone();
        let by = self
            .commanded::<ConversationReceipt>(caller, &params.conversation_id, &request_id)
            .await?;
        let mode = match params.operation {
            ConversationCommandOperation::Create => {
                let wanted = message::wanted_before(params).map_err(malformed)?;
                let created = self.chats.created(by.chat, wanted).await;
                return Ok(receipts::found_chat(request_id, created.map_err(refused)?));
            }
            ConversationCommandOperation::Stop => None,
            ConversationCommandOperation::Submit => Some(SubmissionMode::Queue),
            ConversationCommandOperation::Steer => Some(SubmissionMode::Steer),
        };
        let turn = params.execution_id.clone().ok_or(Malformed);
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
impl Handle<ConversationMessage> for SendingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationMessageParams,
    ) -> Answer<ConversationMessage> {
        let by = self
            .commanded::<ConversationMessage>(caller, &params.conversation_id, &params.request_id)
            .await?;
        let delivery = match params.delivery {
            ConversationMessageDelivery::NextTurn => NoteDelivery::NextTurn,
            ConversationMessageDelivery::RecordOnly => NoteDelivery::RecordOnly,
        };
        let left = self.notes.leave(by, params.text, delivery).await;
        Ok(receipts::left(params.request_id, left.map_err(refused)?))
    }
}

#[async_trait]
impl Handle<ConversationMessageStatus> for SendingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationMessageStatusParams,
    ) -> Answer<ConversationMessageStatus> {
        let request_id = params.request_id;
        let by = self
            .commanded::<ConversationMessageStatus>(caller, &params.conversation_id, &request_id)
            .await?;
        let left = self.notes.left(by).await.map_err(refused)?;
        Ok(receipts::found_note(request_id, left))
    }
}
