//! The SDK's committed-record interest, adapted; no notification authority.

use crate::application::WatchRecords;
use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_ports::agent_execution::sessions::{ChangeWatchError, CommittedChangeWatch};
use nessa_conversation_core::ConversationId;
use nessa_session_records::CommittedChanges;
use std::sync::Arc;

pub struct NessaRecordWatches {
    storage: Arc<dyn CommittedChanges>,
}

impl NessaRecordWatches {
    /// Adapt an already composed storage owner; never reopen storage.
    pub fn new(storage: Arc<dyn CommittedChanges>) -> Self {
        Self { storage }
    }
}

impl WatchRecords for NessaRecordWatches {
    fn watch(
        &self,
        conversation: &ConversationId,
    ) -> Result<CommittedChangeWatch, ChangeWatchError> {
        let id = SessionId::new(conversation.to_string())
            .expect("validated conversation UUID is a valid SDK session identity");
        self.storage.watch(&id)
    }

    fn watch_any(&self) -> Result<CommittedChangeWatch, ChangeWatchError> {
        self.storage.watch_any()
    }
}
