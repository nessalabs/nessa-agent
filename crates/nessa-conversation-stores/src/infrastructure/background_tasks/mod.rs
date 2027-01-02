mod encoding;
mod rows;
#[cfg(unix)]
mod runner;
#[cfg(unix)]
pub use runner::ShepherdBackgroundTasks;
mod sandbox;
pub use sandbox::RoutedBackgroundTasks;

use crate::application::background_tasks::{
    BackgroundCalls, BackgroundRecord, BackgroundRun, BackgroundStore, BackgroundTaskError,
    MAX_BACKGROUND_TASKS, MAX_CONVERSATION_BACKGROUND_TASKS,
};
use crate::domain::{BackgroundTaskId, TaskInitiator};
use nessa_conversation_core::ConversationId;
use nessa_data::local::{
    rusqlite::{params, Connection, OptionalExtension},
    OpenError, Schema,
};
use std::{
    path::Path,
    sync::{Arc, Mutex, PoisonError},
};

pub struct LocalBackgroundTasks {
    connection: Arc<Mutex<Connection>>,
}
impl LocalBackgroundTasks {
    pub fn open(path: &Path) -> Result<Self, OpenError> {
        let connection = nessa_data::local::open(path, &Schema::new(include_str!("schema.sql"))?)?;
        {
            let mut statement = connection.prepare(rows::SELECT)?;
            let mut unreadable = 0_usize;
            for row in statement.query_map([], rows::read)? {
                unreadable += usize::from(row?.is_err());
            }
            if unreadable > 0 {
                tracing::error!(
                    unreadable,
                    path = %path.display(),
                    "saved background tasks cannot be read; they are kept as they are and not resumed"
                );
            }
        }
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
        })
    }
    fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut Connection) -> Result<T, BackgroundTaskError> + Send + 'static,
    ) -> BackgroundRun<'_, Result<T, BackgroundTaskError>> {
        let connection = self.connection.clone();
        Box::pin(async move {
            nessa_telemetry::blocking(move || {
                work(&mut connection.lock().unwrap_or_else(PoisonError::into_inner))
            })
            .await
            .map_err(|_| BackgroundTaskError::Storage)?
        })
    }
}
fn failed(error: nessa_data::local::rusqlite::Error) -> BackgroundTaskError {
    tracing::warn!(%error, "background task store failed");
    BackgroundTaskError::Storage
}
fn read(
    connection: &Connection,
    conversation: &str,
    task: &str,
) -> Result<Option<BackgroundRecord>, BackgroundTaskError> {
    connection
        .query_row(
            &format!("{} WHERE t.conversation = ?1 AND t.task = ?2", rows::SELECT),
            params![conversation, task],
            rows::read,
        )
        .optional()
        .map_err(failed)?
        .transpose()
        .map_err(|_| BackgroundTaskError::Storage)
}
impl BackgroundStore for LocalBackgroundTasks {
    fn read(
        &self,
        conversation: &ConversationId,
        task: &BackgroundTaskId,
    ) -> BackgroundRun<'_, Result<Option<BackgroundRecord>, BackgroundTaskError>> {
        let conversation = conversation.to_string();
        let task = task.as_str().to_owned();
        self.run(move |db| read(db, &conversation, &task))
    }
    fn save(
        &self,
        record: BackgroundRecord,
        previous: Option<u64>,
    ) -> BackgroundRun<'_, Result<(), BackgroundTaskError>> {
        self.run(move |db| {
            let transaction = db.transaction().map_err(failed)?;
            let conversation = record.source.conversation.to_string();
            let old = read(&transaction, &conversation, record.id.as_str())?;
            if old.as_ref() == Some(&record) { return Ok(()); }
            if old.as_ref().map(|r| r.lifecycle.revision()) != previous { return Err(BackgroundTaskError::Conflict); }
            match &old {
                Some(old) if old.source != record.source || old.command != record.command
                    || !record.lifecycle.follows(&old.lifecycle) => return Err(BackgroundTaskError::Conflict),
                None => {
                    if record.lifecycle.revision() != 0 { return Err(BackgroundTaskError::Conflict); }
                    let (total, local): (i64, i64) = transaction.query_row("SELECT COUNT(*), COALESCE(SUM(conversation = ?1), 0) FROM tasks WHERE retained = 1", [&conversation], |row| Ok((row.get(0)?, row.get(1)?))).map_err(failed)?;
                    if total >= MAX_BACKGROUND_TASKS as i64 || local >= MAX_CONVERSATION_BACKGROUND_TASKS as i64 { return Err(BackgroundTaskError::Capacity); }
                }
                _ => (),
            }
            transaction.execute("INSERT INTO tasks (conversation, task, execution, tool_call, revision, retained, record) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) ON CONFLICT(conversation, task) DO UPDATE SET revision = excluded.revision, retained = excluded.retained, record = excluded.record", params![conversation, record.id.as_str(), record.source.execution, record.source.tool_call, i64::try_from(record.lifecycle.revision()).map_err(|_| BackgroundTaskError::Storage)?, record.lifecycle.retains_capacity(), encoding::encode(&record)?]).map_err(failed)?;
            transaction.execute("INSERT INTO transitions (conversation, task, revision, evidence) VALUES (?1, ?2, ?3, ?4)", params![conversation, record.id.as_str(), i64::try_from(record.lifecycle.revision()).map_err(|_| BackgroundTaskError::Storage)?, encoding::evidence(old.as_ref(), &record)?]).map_err(failed)?;
            transaction.commit().map_err(failed)
        })
    }
    fn forget_conversation(
        &self,
        conversation: &ConversationId,
        initiator: TaskInitiator,
    ) -> BackgroundRun<'_, Result<(), BackgroundTaskError>> {
        let conversation = conversation.to_string();
        self.run(move |db| {
            let transaction = db.transaction().map_err(failed)?;
            {
                let retained: bool = transaction.query_row("SELECT EXISTS(SELECT 1 FROM tasks WHERE conversation = ?1 AND retained = 1)", [&conversation], |row| row.get(0)).map_err(failed)?;
                if retained { return Err(BackgroundTaskError::CleanupUnverified); }
                let mut tasks = transaction.prepare("SELECT task FROM tasks WHERE conversation = ?1").map_err(failed)?;
                let tasks = tasks.query_map([&conversation], |row| row.get::<_, String>(0)).map_err(failed)?;
                for task in tasks {
                    let task = task.map_err(failed)?;
                    let stored = transaction.query_row(&format!("{} WHERE t.conversation = ?1 AND t.task = ?2", rows::SELECT), params![conversation, task], rows::read).map_err(failed)?;
                    let Ok(record) = stored else {
                        transaction.execute("INSERT INTO transitions (conversation, task, revision, evidence) SELECT ?1, ?2, COALESCE(MAX(revision), 0) + 1, ?3 FROM transitions WHERE conversation = ?1 AND task = ?2", params![conversation, task, encoding::unreadable_erasure_evidence(&initiator)]).map_err(failed)?;
                        continue;
                    };
                    if record.lifecycle.retains_capacity() { return Err(BackgroundTaskError::CleanupUnverified); }
                    let revision = record.lifecycle.revision().checked_add(1).and_then(|r| i64::try_from(r).ok()).ok_or(BackgroundTaskError::Storage)?;
                    transaction.execute("INSERT INTO transitions (conversation, task, revision, evidence) VALUES (?1, ?2, ?3, ?4)", params![conversation, record.id.as_str(), revision, encoding::erasure_evidence(&record, &initiator)]).map_err(failed)?;
                }
            }
            transaction.execute("DELETE FROM tasks WHERE conversation = ?1", [&conversation]).map_err(failed)?;
            transaction.commit().map_err(failed)
        })
    }
    fn pending(&self) -> BackgroundRun<'_, Result<Vec<BackgroundRecord>, BackgroundTaskError>> {
        self.run(|db| {
            let mut statement = db
                .prepare(&format!("{} WHERE t.retained = 1 LIMIT ?1", rows::SELECT))
                .map_err(failed)?;
            let stored = statement
                .query_map([(MAX_BACKGROUND_TASKS + 1) as i64], rows::read)
                .map_err(failed)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(failed)?;
            if stored.len() > MAX_BACKGROUND_TASKS {
                return Err(BackgroundTaskError::Storage);
            }
            Ok(stored.into_iter().flatten().collect())
        })
    }
    fn for_calls(
        &self,
        conversation: &ConversationId,
        calls: Vec<(String, String)>,
    ) -> BackgroundRun<'_, Result<BackgroundCalls, BackgroundTaskError>> {
        let conversation = conversation.to_string();
        self.run(move |db| {
            let mut statement = db
                .prepare(&format!(
                    "{} WHERE t.conversation = ?1 AND t.execution = ?2 AND t.tool_call = ?3",
                    rows::SELECT
                ))
                .map_err(failed)?;
            let mut found = BackgroundCalls::default();
            for (execution, call) in calls {
                match statement
                    .query_row(params![conversation, execution, call], rows::read)
                    .optional()
                    .map_err(failed)?
                {
                    Some(Ok(record)) => found.records.push(record),
                    Some(Err(rows::Unreadable)) => found.unreadable.push((execution, call)),
                    None => (),
                }
            }
            Ok(found)
        })
    }
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../../tests/conversation/background_store.rs"]
mod tests;
