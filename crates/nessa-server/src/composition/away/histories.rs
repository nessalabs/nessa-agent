use async_trait::async_trait;
use nessa_away::{application::Histories, domain::AwayError};
use nessa_sdk::{
    session_storage::{pack_history, unpack_history, HistoryFileError, RecordStorage},
    sessions::SessionId,
};
use std::{path::Path, sync::Arc};

pub(super) struct StoredHistories(pub(super) Arc<RecordStorage>);

fn session(chat: &str) -> Result<SessionId, AwayError> {
    SessionId::new(chat).map_err(|_| AwayError::NoSession)
}

fn not_carried(error: HistoryFileError) -> AwayError {
    match error {
        HistoryFileError::Disk(error) => AwayError::Record(error.to_string()),
        error => AwayError::History(error.to_string()),
    }
}

#[async_trait]
impl Histories for StoredHistories {
    async fn pack(&self, chat: &str, folder: &Path) -> Result<(), AwayError> {
        let packed = pack_history(self.0.as_ref(), session(chat)?, folder).await;
        packed.map_err(not_carried)
    }

    async fn unpack(&self, chat: &str, folder: &Path) -> Result<(), AwayError> {
        let unpacked = unpack_history(self.0.as_ref(), session(chat)?, folder).await;
        unpacked.map_err(not_carried)
    }
}
