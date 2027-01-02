#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod agent_tools;
mod conversation_service;
mod copies;
pub mod copying;
pub mod infrastructure;
pub mod reading;
mod wire;

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_databases::methods::{
    DatabasesList, DatabasesListError, DatabasesListRows, DatabasesListRowsError,
    DatabasesListTables, DatabasesListTablesError, DatabasesSetBack, DatabasesSetBackError,
};
use nessa_contract_databases::shapes::{
    DatabaseQueryRefusedDetails, DatabasesListParams, DatabasesListResult, DatabasesListRowsParams,
    DatabasesListRowsResult, DatabasesListTablesParams, DatabasesListTablesResult,
    DatabasesSetBackParams, DatabasesSetBackResult,
};
use nessa_conversation_core::ConversationId;
use nessa_databases_talk::Refusal;
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
use nessa_gateway_readers::{FoldersOfChats, NoFolder};
use nessa_product_values::SharedRefusal;
use uuid::Uuid;

pub use conversation_service::DatabaseTools;
pub use copies::CopiesOfChats;

use reading::{Asking, NotRead, Reading, Until, View, Who};

pub struct DatabasesArea {
    reading: Option<Arc<Reading>>,
    chats: Arc<dyn FoldersOfChats>,
    copies: Option<Arc<dyn CopiesOfChats>>,
}

impl DatabasesArea {
    pub fn new(
        reading: Option<Arc<Reading>>,
        chats: Arc<dyn FoldersOfChats>,
        copies: Option<Arc<dyn CopiesOfChats>>,
    ) -> Arc<Self> {
        Arc::new(Self {
            reading,
            chats,
            copies,
        })
    }

    pub fn routes(self: &Arc<Self>) -> Routes {
        Routes::new()
            .on::<DatabasesList, _>(self)
            .on::<DatabasesListTables, _>(self)
            .on::<DatabasesListRows, _>(self)
            .on::<DatabasesSetBack, _>(self)
    }

    fn reading(&self) -> Result<&Reading, SharedRefusal> {
        self.reading.as_deref().ok_or(SharedRefusal::NotSupported)
    }

    async fn folder(&self, caller: &Caller, chat: &ConversationId) -> Result<PathBuf, NotRead> {
        let folder = self
            .chats
            .folder_for_terminals(caller, caller.frame(), chat)
            .await;
        folder.map_err(|why| match why {
            NoFolder::NoSuchChat => NotRead::NoSuchChat,
            NoFolder::ChatIsElsewhere => NotRead::ChatIsElsewhere,
            NoFolder::Unavailable => NotRead::NoRight,
        })
    }
}

fn chat(session: &str) -> Result<ConversationId, SharedRefusal> {
    ConversationId::new(session).map_err(|_| SharedRefusal::InvalidRequest)
}

fn asked_by(caller: &Caller, chat: &ConversationId) -> Asking {
    Asking {
        request: caller.frame().to_owned(),
        who: Who::Person {
            principal: caller.principal().as_str().into(),
            credential: caller.credential().as_str().into(),
        },
        chat: chat.clone(),
    }
}

fn newer_in(caller: &Caller, view: &str, number: u64) -> Result<Until, SharedRefusal> {
    Uuid::try_parse(view).map_err(|_| SharedRefusal::InvalidRequest)?;
    let view = View {
        of: caller.credential().as_str().to_owned(),
        id: view.to_owned(),
    };
    Ok(Until::NewerIn(view, number))
}

macro_rules! not_read {
    ($error:ident, $no_table:expr) => {
        |why: NotRead| match why {
            NotRead::NoSuchChat => Refused::Because($error::SessionNotFound),
            NotRead::ChatIsElsewhere => Refused::Because($error::SessionWorksElsewhere),
            NotRead::NoRight | NotRead::NotOnRecord => Refused::Shared(SharedRefusal::Unavailable),
            NotRead::Busy => Refused::Because($error::DatabasesBusy),
            NotRead::Late | NotRead::Broken => Refused::Because($error::DatabaseNotAnswered),
            NotRead::Stopped => Refused::Because($error::DatabaseQuestionReplaced),
            NotRead::Refused(why) => {
                match why {
                    Refusal::Gone => Refused::Because($error::DatabaseGone),
                    Refusal::AnotherNow => Refused::Because($error::DatabaseIsAnother),
                    Refusal::Elsewhere => Refused::Because($error::DatabaseElsewhere),
                    Refusal::NoTable => $no_table,
                    Refusal::Query(message) => Refused::Because($error::DatabaseQueryRefused(
                        DatabaseQueryRefusedDetails { message },
                    )),
                    Refusal::TooSlow => Refused::Because($error::DatabaseTooSlow),
                    Refusal::Unreachable
                    | Refusal::Interrupted
                    | Refusal::InUse
                    | Refusal::TooLarge
                    | Refusal::NoRoom
                    | Refusal::NotAllowed
                    | Refusal::NoProgram => Refused::Because($error::DatabaseUnreachable),
                    Refusal::SignIn => Refused::Because($error::DatabaseSignInRefused),
                    Refusal::NotUnderstood => Refused::Shared(SharedRefusal::InvalidRequest),
                }
            }
        }
    };
}

#[async_trait]
impl Handle<DatabasesList> for DatabasesArea {
    async fn handle(
        &self,
        caller: &Caller,
        asked: DatabasesListParams,
    ) -> Result<DatabasesListResult, Refused<DatabasesListError>> {
        let reading = self.reading().map_err(Refused::Shared)?;
        let chat = chat(&asked.session_id).map_err(Refused::Shared)?;
        let found = match self.folder(caller, &chat).await {
            Ok(folder) => reading.find_unasked(&folder).await,
            Err(why) => Err(why),
        };
        let found = found.map_err(|why| match why {
            NotRead::NoSuchChat => Refused::Because(DatabasesListError::SessionNotFound),
            NotRead::ChatIsElsewhere => Refused::Because(DatabasesListError::SessionWorksElsewhere),
            NotRead::NoRight | NotRead::NotOnRecord => Refused::Shared(SharedRefusal::Unavailable),
            NotRead::Busy => Refused::Because(DatabasesListError::DatabasesBusy),
            NotRead::Late | NotRead::Broken | NotRead::Stopped | NotRead::Refused(_) => {
                Refused::Because(DatabasesListError::DatabaseNotAnswered)
            }
        })?;
        let copies = match &self.copies {
            Some(copies) => copies.copies(caller, &chat).await.unwrap_or_else(|error| {
                tracing::warn!(%error, %chat, "how a chat's own databases stand can't be told");
                Some(copies::NOT_KNOWN)
            }),
            None => None,
        };
        Ok(DatabasesListResult {
            copies: copies.map(copies::shown),
            items: found.databases.into_iter().map(wire::database).collect(),
            has_more: found.has_more,
        })
    }
}

#[async_trait]
impl Handle<DatabasesSetBack> for DatabasesArea {
    async fn handle(
        &self,
        caller: &Caller,
        asked: DatabasesSetBackParams,
    ) -> Result<DatabasesSetBackResult, Refused<DatabasesSetBackError>> {
        let chat = chat(&asked.session_id).map_err(Refused::Shared)?;
        if let Err(why) = self.folder(caller, &chat).await {
            return Err(match why {
                NotRead::NoSuchChat => Refused::Because(DatabasesSetBackError::SessionNotFound),
                NotRead::ChatIsElsewhere => {
                    Refused::Because(DatabasesSetBackError::SessionWorksElsewhere)
                }
                _ => Refused::Shared(SharedRefusal::Unavailable),
            });
        }
        let copies = self.copies.as_ref();
        let copies = copies.ok_or(Refused::Shared(SharedRefusal::NotSupported))?;
        copies::answered(
            copies
                .set_back(
                    caller,
                    &chat,
                    (asked.path, asked.replaces),
                    asked.request_id,
                )
                .await,
        )
    }
}

#[async_trait]
impl Handle<DatabasesListTables> for DatabasesArea {
    async fn handle(
        &self,
        caller: &Caller,
        asked: DatabasesListTablesParams,
    ) -> Result<DatabasesListTablesResult, Refused<DatabasesListTablesError>> {
        let reading = self.reading().map_err(Refused::Shared)?;
        let chat = chat(&asked.session_id).map_err(Refused::Shared)?;
        let until = newer_in(caller, &asked.view_id, asked.number).map_err(Refused::Shared)?;
        let database = wire::asked_database(asked.database).map_err(Refused::Shared)?;
        let folder = self.folder(caller, &chat).await;
        let tables = reading
            .tables(
                asked_by(caller, &chat),
                folder.as_deref().map_err(Clone::clone),
                database,
                until,
            )
            .await
            .map_err(not_read!(
                DatabasesListTablesError,
                Refused::Shared(SharedRefusal::Unavailable)
            ))?;
        Ok(DatabasesListTablesResult {
            items: tables.tables.into_iter().map(wire::table).collect(),
            has_more: tables.has_more,
        })
    }
}

#[async_trait]
impl Handle<DatabasesListRows> for DatabasesArea {
    async fn handle(
        &self,
        caller: &Caller,
        asked: DatabasesListRowsParams,
    ) -> Result<DatabasesListRowsResult, Refused<DatabasesListRowsError>> {
        let reading = self.reading().map_err(Refused::Shared)?;
        let chat = chat(&asked.session_id).map_err(Refused::Shared)?;
        let until = newer_in(caller, &asked.view_id, asked.number).map_err(Refused::Shared)?;
        let (database, query) = wire::asked_rows(asked).map_err(Refused::Shared)?;
        let folder = self.folder(caller, &chat).await;
        let rows = reading
            .rows(
                asked_by(caller, &chat),
                folder.as_deref().map_err(Clone::clone),
                database,
                query,
                until,
            )
            .await
            .map_err(not_read!(
                DatabasesListRowsError,
                Refused::Because(DatabasesListRowsError::DatabaseTableNotFound)
            ))?;
        Ok(wire::rows(rows))
    }
}
