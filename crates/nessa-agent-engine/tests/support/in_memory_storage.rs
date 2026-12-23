//! `nessa-session-store`'s memory adapter, compiled against this crate's own
//! test build. The adapter hashes what the store's codec writes; here a save is
//! hashed by its debug text, which tells two saves apart just as well.
use crate::agent_execution::sessions::{SessionChange, StorageError};

#[path = "../../../nessa-session-store/src/memory.rs"]
mod memory;
pub(crate) use memory::InMemoryStorage;

mod snapshot {
    use super::{SessionChange, StorageError};

    pub(super) fn encode_semantic_batch(
        changes: &[SessionChange],
    ) -> Result<Vec<u8>, StorageError> {
        Ok(format!("{changes:?}").into_bytes())
    }
}
mod save_group {
    use super::StorageError;

    pub(super) fn validate_unit_payload(_payload: &[u8]) -> Result<(), StorageError> {
        Ok(())
    }
}
