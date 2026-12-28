use super::{asker, chat_of, logged};
use crate::{
    application::{folders::sent, Admitted, ChatCopies, Fetched, FolderCalls},
    domain::AwayError,
};
use async_trait::async_trait;
use nessa_contract_machines::{
    methods::{FolderCallsAnswer, FolderCallsAnswerError, FolderCallsTake, FolderCallsTakeError},
    shapes::{FolderCallsAnswerParams, FolderCallsTakeParams, FolderCallsTakeResult},
};
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
use nessa_product_values::{shapes::EmptyResult, SharedRefusal};
use std::{sync::Arc, time::Duration};

const LONGEST_WAIT_SECONDS: u64 = 25;
const NAMED: usize = 500;

pub struct FolderCallsArea {
    pub calls: Arc<FolderCalls>,
    pub copies: Arc<ChatCopies>,
}

fn unavailable<E>(what: &str, chat: &str, error: &AwayError) -> Refused<E> {
    logged(what, chat, error);
    Refused::Shared(SharedRefusal::Unavailable)
}

impl FolderCallsArea {
    pub fn not_set_up() -> Routes {
        Routes::new()
            .not_set_up::<FolderCallsTake>()
            .not_set_up::<FolderCallsAnswer>()
    }

    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<FolderCallsTake, _>(&area)
            .on::<FolderCallsAnswer, _>(&area)
    }

    async fn is_any_at_work(&self, chats: &[String]) -> bool {
        for chat in chats {
            if self.copies.is_at_work(chat).await {
                return true;
            }
        }
        false
    }
}

#[async_trait]
impl Handle<FolderCallsTake> for FolderCallsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: FolderCallsTakeParams,
    ) -> Result<FolderCallsTakeResult, Refused<FolderCallsTakeError>> {
        if params.session_ids.len() > NAMED
            || params.working_call_ids.len() > NAMED
            || params.wait_seconds > LONGEST_WAIT_SECONDS
        {
            return Err(Refused::Shared(SharedRefusal::InvalidRequest));
        }
        let mut chats = Vec::new();
        for chat in &params.session_ids {
            let chat = chat_of("take", chat)?;
            match self.copies.admits(&chat, &asker(caller)).await {
                Ok(Admitted::Yes) => chats.push(chat),
                Ok(Admitted::No | Admitted::NoCopy) => {}
                Err(error) => return Err(unavailable("take", &chat, &error)),
            }
        }
        let working = &params.working_call_ids;
        let most = Duration::from_secs(params.wait_seconds);
        let Fetched { call, ended } = self.calls.take(&chats, working, most).await;
        let at_work = call.is_some() || self.is_any_at_work(&chats).await;
        Ok(FolderCallsTakeResult {
            call: call.map(sent),
            ended_call_ids: ended,
            at_work,
        })
    }
}

#[async_trait]
impl Handle<FolderCallsAnswer> for FolderCallsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: FolderCallsAnswerParams,
    ) -> Result<EmptyResult, Refused<FolderCallsAnswerError>> {
        let Some(chat) = self.calls.chat_of(&params.call_id) else {
            return Ok(EmptyResult {});
        };
        match self.copies.admits(&chat, &asker(caller)).await {
            Ok(Admitted::Yes) => {}
            Ok(Admitted::No | Admitted::NoCopy) => {
                return Err(Refused::Shared(SharedRefusal::NotAllowed))
            }
            Err(error) => return Err(unavailable("answer", &chat, &error)),
        }
        let answer = if params.done {
            Ok(params.said)
        } else {
            Err(params.said)
        };
        self.calls.answer(&params.call_id, answer);
        Ok(EmptyResult {})
    }
}
