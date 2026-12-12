//! The decorator around the conversation service's `SessionStorage`: every
//! write that can change a chat's artifacts marks the chat owed first.

use super::{ArtifactListingIndex, OwedFailure};
use crate::application::session_conversation;
use nessa_sdk::application::agent_execution::sessions::{
    CommittedEventReader, CommittedSession, EventFuture, EventStart, SessionChange, SessionLoad,
    SessionSaveGeneration, SessionSaveReceipt, SessionSaveUnit, SessionStorage,
    SessionStorageLease, StorageError, StorageFuture,
};
use nessa_sdk::domain::agent_execution::sessions::SessionId;
use std::future::Future;
use std::sync::Arc;

/// `SessionStorage` that marks a chat owed in the Library's listing before
/// any write that can change its artifacts: a save whose units hold an
/// artifact record or removal (a unit a failed save left pending is sent
/// again with the next save, so it is seen there), an erase, and a discard
/// of unreadable history.
///
/// Each such write takes the listing's lock of the chat, writes the owed
/// mark, then runs the inner write in a task of its own that holds the lock
/// until the write ends, even if its caller stops waiting, and wakes the
/// drain. A mark that cannot be written refuses the write with
/// [`StorageError::Io`]: the SDK keeps a refused save's units pending and
/// sends them again with its next save. Every other call goes straight to the
/// inner storage.
pub struct ListingStorage {
    inner: Arc<dyn SessionStorage>,
    index: Arc<ArtifactListingIndex>,
}

impl ListingStorage {
    pub fn new(inner: Arc<dyn SessionStorage>, index: Arc<ArtifactListingIndex>) -> Self {
        Self { inner, index }
    }

    /// A lease whose artifact writes mark its conversation owed; a session
    /// that names no conversation lists nothing and is left as it is.
    fn lease(
        &self,
        id: SessionId,
        inner: Box<dyn SessionStorageLease>,
    ) -> Box<dyn SessionStorageLease> {
        match session_conversation(&id) {
            Some(conversation) => Box::new(ListingLease {
                conversation: conversation.to_string(),
                inner: Arc::from(inner),
                index: self.index.clone(),
            }),
            None => inner,
        }
    }
}

/// Whether a save of `units` can change the chat's artifacts.
fn changes_artifacts(units: &[SessionSaveUnit]) -> bool {
    units
        .iter()
        .flat_map(SessionSaveUnit::changes)
        .any(|change| {
            matches!(
                change,
                SessionChange::Artifact(_) | SessionChange::ArtifactRemoved { .. }
            )
        })
}

/// [`ArtifactListingIndex::owed_write`], answered as storage answers.
async fn owed_write<T, F>(
    index: Arc<ArtifactListingIndex>,
    conversation: String,
    write: F,
) -> Result<T, StorageError>
where
    T: Send + 'static,
    F: Future<Output = Result<T, StorageError>> + Send + 'static,
{
    match index.owed_write(conversation, write).await {
        Ok(written) => written,
        Err(OwedFailure::Refused) => Err(StorageError::Io(
            "the Library listing could not mark this chat owed".into(),
        )),
        Err(OwedFailure::Ended) => Err(StorageError::Io(
            "the Library listing's write task ended".into(),
        )),
    }
}

impl SessionStorage for ListingStorage {
    fn events(
        &self,
        id: SessionId,
        start: EventStart,
    ) -> EventFuture<'_, Box<dyn CommittedEventReader>> {
        self.inner.events(id, start)
    }

    fn read_committed(&self, id: SessionId) -> StorageFuture<'_, Option<CommittedSession>> {
        self.inner.read_committed(id)
    }

    fn shutdown(&self) -> StorageFuture<'_, ()> {
        self.inner.shutdown()
    }

    fn open(&self, id: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
        Box::pin(async move {
            let lease = self.inner.open(id.clone()).await?;
            Ok(self.lease(id, lease))
        })
    }

    fn open_existing(
        &self,
        id: SessionId,
    ) -> StorageFuture<'_, Option<Box<dyn SessionStorageLease>>> {
        Box::pin(async move {
            Ok(self
                .inner
                .open_existing(id.clone())
                .await?
                .map(|lease| self.lease(id, lease)))
        })
    }

    fn discard_unreadable(&self, id: SessionId) -> StorageFuture<'_, ()> {
        let Some(conversation) = session_conversation(&id) else {
            return self.inner.discard_unreadable(id);
        };
        let inner = self.inner.clone();
        let conversation = conversation.to_string();
        Box::pin(owed_write(self.index.clone(), conversation, async move {
            inner.discard_unreadable(id).await
        }))
    }
}

struct ListingLease {
    conversation: String,
    inner: Arc<dyn SessionStorageLease>,
    index: Arc<ArtifactListingIndex>,
}

impl SessionStorageLease for ListingLease {
    fn load(&self) -> StorageFuture<'_, SessionLoad> {
        self.inner.load()
    }

    fn save_changes(
        &self,
        binding: SessionSaveGeneration,
        units: Vec<SessionSaveUnit>,
    ) -> StorageFuture<'_, SessionSaveReceipt> {
        if !changes_artifacts(&units) {
            return self.inner.save_changes(binding, units);
        }
        let inner = self.inner.clone();
        Box::pin(owed_write(
            self.index.clone(),
            self.conversation.clone(),
            async move { inner.save_changes(binding, units).await },
        ))
    }

    fn erase(&self) -> StorageFuture<'_, ()> {
        let inner = self.inner.clone();
        Box::pin(owed_write(
            self.index.clone(),
            self.conversation.clone(),
            async move { inner.erase().await },
        ))
    }
}
