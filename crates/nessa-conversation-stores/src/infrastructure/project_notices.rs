use crate::application::{
    ConversationCaller, ConversationError, ConversationFuture, PersonMessage, ProjectNoticeStore,
    WaitingNotice,
};
use nessa_auth_ports::{domain::OrganizationId, domain::PrincipalId};
use nessa_conversation_core::ConversationId;
use nessa_data::local::{
    rusqlite::{self, params, Connection, Row},
    OpenError, Schema,
};
use std::{
    path::Path,
    sync::{Arc, Mutex, PoisonError},
};

const DEFINITION: &str = include_str!("project_notices.sql");

pub struct LocalProjectNotices {
    connection: Arc<Mutex<Connection>>,
}

impl LocalProjectNotices {
    pub fn open(path: &Path) -> Result<Self, OpenError> {
        let connection = nessa_data::local::open(path, &Schema::new(DEFINITION)?)?;
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
        })
    }

    fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut Connection) -> rusqlite::Result<T> + Send + 'static,
    ) -> ConversationFuture<'_, T> {
        let connection = self.connection.clone();
        Box::pin(async move {
            nessa_telemetry::blocking(move || {
                let mut connection = connection.lock().unwrap_or_else(PoisonError::into_inner);
                work(&mut connection)
            })
            .await
            .map_err(|_| ConversationError::Metadata)?
            .map_err(|error| {
                tracing::warn!(%error, "the project notice store did not answer");
                ConversationError::Metadata
            })
        })
    }

    fn each(
        &self,
        ids: Vec<i64>,
        work: impl Fn(&rusqlite::Transaction<'_>, i64) -> rusqlite::Result<usize> + Send + 'static,
    ) -> ConversationFuture<'_, ()> {
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            for id in ids {
                work(&transaction, id)?;
            }
            transaction.commit()
        })
    }
}

fn waiting(row: &Row<'_>) -> rusqlite::Result<Option<WaitingNotice>> {
    let id = row.get(0)?;
    let chat: String = row.get(1)?;
    let organization: String = row.get(3)?;
    let principal: String = row.get(4)?;
    let (Ok(chat), Ok(organization_id), Ok(principal_id)) = (
        ConversationId::new(&chat),
        OrganizationId::new(organization),
        PrincipalId::new(principal),
    ) else {
        tracing::warn!(id, "a saved project notice names an invalid identity");
        return Ok(None);
    };
    Ok(Some(WaitingNotice {
        id,
        message: PersonMessage {
            chat,
            execution: row.get(2)?,
            caller: ConversationCaller {
                organization_id,
                principal_id,
                surface_id: row.get(5)?,
                action_id: row.get(6)?,
                person: None,
            },
        },
        delivery: row.get(7)?,
    }))
}

impl ProjectNoticeStore for LocalProjectNotices {
    fn save(
        &self,
        watcher: &ConversationId,
        message: &PersonMessage,
    ) -> ConversationFuture<'_, ()> {
        let watcher = watcher.to_string();
        let message = message.clone();
        self.run(move |connection| {
            let caller = &message.caller;
            connection.execute(
                "INSERT OR REPLACE INTO project_notices (watcher, chat, execution, organization_id, \
                 principal_id, surface_id, action_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    watcher,
                    message.chat.to_string(),
                    message.execution,
                    caller.organization_id.as_str(),
                    caller.principal_id.as_str(),
                    caller.surface_id,
                    caller.action_id,
                ],
            )?;
            Ok(())
        })
    }

    fn waiting(&self, watcher: &ConversationId) -> ConversationFuture<'_, Vec<WaitingNotice>> {
        let watcher = watcher.to_string();
        self.run(move |connection| {
            let found: rusqlite::Result<Vec<_>> = connection
                .prepare(
                    "SELECT id, chat, execution, organization_id, principal_id, surface_id, \
                     action_id, delivery FROM project_notices WHERE watcher = ?1 ORDER BY id",
                )?
                .query_map([watcher], waiting)?
                .collect();
            Ok(found?.into_iter().flatten().collect())
        })
    }

    fn watchers(&self) -> ConversationFuture<'_, Vec<ConversationId>> {
        self.run(|connection| {
            let found: rusqlite::Result<Vec<String>> = connection
                .prepare("SELECT DISTINCT watcher FROM project_notices ORDER BY watcher")?
                .query_map([], |row| row.get(0))?
                .collect();
            Ok(found?
                .into_iter()
                .filter_map(|watcher| ConversationId::new(&watcher).ok())
                .collect())
        })
    }

    fn hand_over(&self, ids: Vec<i64>, delivery: &str) -> ConversationFuture<'_, ()> {
        let delivery = delivery.to_owned();
        self.each(ids, move |transaction, id| {
            transaction.execute(
                "UPDATE project_notices SET delivery = ?2 WHERE id = ?1",
                params![id, delivery],
            )
        })
    }

    fn settle(&self, ids: Vec<i64>) -> ConversationFuture<'_, ()> {
        self.each(ids, |transaction, id| {
            transaction.execute("DELETE FROM project_notices WHERE id = ?1", [id])
        })
    }

    fn forget_conversation(&self, id: &ConversationId) -> ConversationFuture<'_, ()> {
        let id = id.to_string();
        self.run(move |connection| {
            connection.execute(
                "DELETE FROM project_notices WHERE watcher = ?1 OR chat = ?1",
                [id],
            )?;
            Ok(())
        })
    }
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
mod tests {
    use super::*;

    fn chat(number: u8) -> ConversationId {
        ConversationId::new(&format!("00000000-0000-4000-8000-00000000000{number}")).unwrap()
    }

    fn message(number: u8, execution: &str) -> PersonMessage {
        PersonMessage {
            chat: chat(number),
            execution: execution.into(),
            caller: ConversationCaller {
                organization_id: OrganizationId::new("org").unwrap(),
                principal_id: PrincipalId::new("person").unwrap(),
                surface_id: "phone".into(),
                action_id: format!("{execution}-send"),
                person: None,
            },
        }
    }

    #[tokio::test]
    async fn waiting_notices_survive_reopening_in_order_until_settled() {
        let directory = tempfile::tempdir().unwrap();
        let private = directory.path().join("conversations");
        nessa_local_storage::create_directory(&private).unwrap();
        let path = private.join("project-notices.sqlite3");
        let (lead, other) = (chat(1), chat(2));
        {
            let store = LocalProjectNotices::open(&path).unwrap();
            for (watcher, number, execution) in [(&lead, 4, "a"), (&lead, 3, "b"), (&other, 3, "c")]
            {
                store
                    .save(watcher, &message(number, execution))
                    .await
                    .unwrap();
            }
        }
        let store = LocalProjectNotices::open(&path).unwrap();
        let before = store.waiting(&lead).await.unwrap()[0].id;
        store.save(&lead, &message(4, "a")).await.unwrap();
        store.settle(vec![before]).await.unwrap();
        assert_eq!(
            store.watchers().await.unwrap(),
            [lead.clone(), other.clone()]
        );
        let waiting = store.waiting(&lead).await.unwrap();
        let named: Vec<_> = waiting
            .iter()
            .map(|notice| notice.message.execution.as_str())
            .collect();
        assert_eq!(named, ["b", "a"]);
        assert_eq!(waiting[0].message.chat, chat(3));
        assert_eq!(waiting[0].message.caller.surface_id, "phone");
        assert_eq!(waiting[0].message.caller.action_id, "b-send");
        assert_eq!(waiting[0].delivery, None);
        store.hand_over(vec![waiting[1].id], "told").await.unwrap();
        let deliveries: Vec<_> = store
            .waiting(&lead)
            .await
            .unwrap()
            .into_iter()
            .map(|notice| notice.delivery)
            .collect();
        assert_eq!(deliveries, [None, Some("told".to_owned())]);
        store.settle(vec![waiting[1].id]).await.unwrap();
        assert_eq!(store.waiting(&lead).await.unwrap().len(), 1);
        store.forget_conversation(&chat(3)).await.unwrap();
        assert!(store.watchers().await.unwrap().is_empty());
    }
}
