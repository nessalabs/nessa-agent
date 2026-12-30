#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod infrastructure;

use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;
use nessa_apis_talk::{Answer, Listed, Question, Refusal};
use nessa_contract_apis::methods::{
    ApiRequestsGet, ApiRequestsGetError, ApiRequestsList, ApiRequestsListError,
};
use nessa_contract_apis::shapes::{
    ApiRequest, ApiRequestsGetParams, ApiRequestsGetResult, ApiRequestsListParams,
    ApiRequestsListResult,
};
use nessa_conversation_core::ConversationId;
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
use nessa_gateway_readers::{FoldersOfChats, NoAnswer, NoFolder, Reader, MOST_READERS};
use nessa_product_values::SharedRefusal;
use tokio::sync::{watch, Semaphore};

pub struct Looking {
    reader: Arc<dyn Reader<Question, Answer>>,
    room: Semaphore,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NotRead {
    NotSupported,
    NotUnderstood,
    NoRight,
    NoSuchChat,
    ChatIsElsewhere,
    Busy,
    NotAnswered,
    Gone,
    TooLarge,
}

impl Looking {
    pub fn new(reader: Arc<dyn Reader<Question, Answer>>) -> Arc<Self> {
        Arc::new(Self {
            reader,
            room: Semaphore::new(MOST_READERS),
        })
    }

    async fn read(&self, question: &Question) -> Result<Answer, NotRead> {
        let _place = self.room.try_acquire().map_err(|_| NotRead::Busy)?;
        let (_going, stop) = watch::channel(false);
        match self.reader.read(question, stop).await {
            Ok(Answer::Refused { refusal }) => Err(match refusal {
                Refusal::Gone => NotRead::Gone,
                Refusal::TooLarge => NotRead::TooLarge,
                Refusal::NotUnderstood => NotRead::NotAnswered,
            }),
            Ok(answer) => Ok(answer),
            Err(
                NoAnswer::Late | NoAnswer::Stopped | NoAnswer::Broken | NoAnswer::TooLongAQuestion,
            ) => Err(NotRead::NotAnswered),
        }
    }
}

pub struct ApisArea {
    looking: Option<Arc<Looking>>,
    chats: Arc<dyn FoldersOfChats>,
}

impl ApisArea {
    pub fn new(looking: Option<Arc<Looking>>, chats: Arc<dyn FoldersOfChats>) -> Arc<Self> {
        Arc::new(Self { looking, chats })
    }

    pub fn routes(self: &Arc<Self>) -> Routes {
        Routes::new()
            .on::<ApiRequestsList, _>(self)
            .on::<ApiRequestsGet, _>(self)
    }

    async fn asks(
        &self,
        caller: &Caller,
        session: &str,
        question: impl FnOnce(String) -> Question + Send,
    ) -> Result<Answer, NotRead> {
        let looking = self.looking.as_deref().ok_or(NotRead::NotSupported)?;
        let chat = ConversationId::new(session).map_err(|_| NotRead::NotUnderstood)?;
        let folder = self
            .chats
            .folder_for_terminals(caller, caller.frame(), &chat)
            .await
            .map_err(|why| match why {
                NoFolder::NoSuchChat => NotRead::NoSuchChat,
                NoFolder::ChatIsElsewhere => NotRead::ChatIsElsewhere,
                NoFolder::Unavailable => NotRead::NoRight,
            })?;
        looking.read(&question(written(&folder)?)).await
    }
}

fn written(folder: &Path) -> Result<String, NotRead> {
    folder
        .to_str()
        .map(str::to_owned)
        .ok_or(NotRead::NotAnswered)
}

macro_rules! not_read {
    ($error:ident, $gone:expr, $too_large:expr) => {
        |why: NotRead| match why {
            NotRead::NotSupported => Refused::Shared(SharedRefusal::NotSupported),
            NotRead::NotUnderstood => Refused::Shared(SharedRefusal::InvalidRequest),
            NotRead::NoRight => Refused::Shared(SharedRefusal::Unavailable),
            NotRead::NoSuchChat => Refused::Because($error::SessionNotFound),
            NotRead::ChatIsElsewhere => Refused::Because($error::SessionWorksElsewhere),
            NotRead::Busy => Refused::Because($error::ApiRequestsBusy),
            NotRead::NotAnswered => Refused::Because($error::ApiRequestsNotAnswered),
            NotRead::Gone => Refused::Because($gone),
            NotRead::TooLarge => Refused::Because($too_large),
        }
    };
}

#[async_trait]
impl Handle<ApiRequestsList> for ApisArea {
    async fn handle(
        &self,
        caller: &Caller,
        asked: ApiRequestsListParams,
    ) -> Result<ApiRequestsListResult, Refused<ApiRequestsListError>> {
        let answer = self
            .asks(caller, &asked.session_id, |folder| Question::List {
                folder,
            })
            .await;
        let found = match answer {
            Ok(Answer::Found { found }) => Ok(found),
            Ok(_) => Err(NotRead::NotAnswered),
            Err(why) => Err(why),
        };
        let found = found.map_err(not_read!(
            ApiRequestsListError,
            ApiRequestsListError::ApiRequestsNotAnswered,
            ApiRequestsListError::ApiRequestsNotAnswered
        ))?;
        Ok(ApiRequestsListResult {
            items: found.requests.into_iter().map(listed).collect(),
            has_more: found.has_more,
        })
    }
}

#[async_trait]
impl Handle<ApiRequestsGet> for ApisArea {
    async fn handle(
        &self,
        caller: &Caller,
        asked: ApiRequestsGetParams,
    ) -> Result<ApiRequestsGetResult, Refused<ApiRequestsGetError>> {
        let id = asked.id;
        let answer = self
            .asks(caller, &asked.session_id, |folder| Question::Get {
                folder,
                id,
            })
            .await;
        let text = match answer {
            Ok(Answer::Text { text, mark }) => Ok((text, mark)),
            Ok(_) => Err(NotRead::NotAnswered),
            Err(why) => Err(why),
        };
        let (text, mark) = text.map_err(not_read!(
            ApiRequestsGetError,
            ApiRequestsGetError::ApiRequestGone,
            ApiRequestsGetError::ApiRequestTooLarge
        ))?;
        Ok(ApiRequestsGetResult {
            method: text.method,
            address: text.address,
            headers: text.headers,
            body: text.body,
            body_file: text.body_file,
            mark,
        })
    }
}

fn listed(one: Listed) -> ApiRequest {
    ApiRequest {
        id: one.id,
        file: one.file,
        name: one.name,
        method: one.method,
        address: one.address,
        mark: one.mark,
    }
}
