use nessa_agent_ports::agent_execution::sessions::{ChangeWatchError, CommittedChangeWatch};
use nessa_conversation_core::ConversationId;

pub trait WatchRecords: Send + Sync {
    fn watch(
        &self,
        conversation: &ConversationId,
    ) -> Result<CommittedChangeWatch, ChangeWatchError>;

    fn watch_any(&self) -> Result<CommittedChangeWatch, ChangeWatchError>;
}
