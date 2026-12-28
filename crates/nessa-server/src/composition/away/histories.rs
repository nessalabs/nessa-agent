use async_trait::async_trait;
use nessa_away::{application::Histories, domain::AwayError};
use nessa_sdk::{
    session_storage::{
        pack_history, unpack_history, unpack_history_as, HistoryCopyError, HistoryFileError,
        RecordStorage,
    },
    sessions::{SessionId, SessionStorage},
};
use std::{future::Future, path::Path, sync::Arc};

pub(super) struct StoredHistories(pub(super) Arc<RecordStorage>);

fn session(chat: &str) -> Result<SessionId, AwayError> {
    SessionId::new(chat).map_err(|_| AwayError::NoSession)
}

fn unread(error: impl std::fmt::Display) -> AwayError {
    AwayError::Record(error.to_string())
}

async fn aside<T: Send + 'static>(
    work: impl Future<Output = Result<T, HistoryFileError>> + Send + 'static,
) -> Result<T, AwayError> {
    let runtime = tokio::runtime::Handle::current();
    nessa_telemetry::blocking(move || runtime.block_on(work))
        .await
        .map_err(unread)?
        .map_err(not_carried)
}

fn not_carried(error: HistoryFileError) -> AwayError {
    match error {
        HistoryFileError::Disk(error) => unread(error),
        HistoryFileError::History(
            error @ (HistoryCopyError::Storage(_) | HistoryCopyError::Read(_)),
        ) => unread(error),
        error => AwayError::History(error.to_string()),
    }
}

#[async_trait]
impl Histories for StoredHistories {
    async fn pack(&self, chat: &str, folder: &Path) -> Result<(), AwayError> {
        let (storage, chat, folder) = (self.0.clone(), session(chat)?, folder.to_owned());
        aside(async move { pack_history(storage.as_ref(), chat, &folder).await }).await
    }

    async fn unpack(&self, chat: &str, folder: &Path) -> Result<(), AwayError> {
        let (storage, chat, folder) = (self.0.clone(), session(chat)?, folder.to_owned());
        aside(async move { unpack_history(storage.as_ref(), chat, &folder).await }).await
    }

    async fn unpack_as(&self, chat: &str, folder: &Path) -> Result<(), AwayError> {
        let (storage, chat, folder) = (self.0.clone(), session(chat)?, folder.to_owned());
        aside(async move { unpack_history_as(storage.as_ref(), chat, &folder).await }).await
    }

    async fn erase(&self, chat: &str) -> Result<(), AwayError> {
        let kept = self.0.open_existing(session(chat)?).await.map_err(unread)?;
        match kept {
            Some(kept) => kept.erase().await.map_err(unread),
            None => Ok(()),
        }
    }
}
