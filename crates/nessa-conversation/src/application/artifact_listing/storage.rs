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

pub struct ListingStorage {
    inner: Arc<dyn SessionStorage>,
    index: Arc<ArtifactListingIndex>,
}

impl ListingStorage {
    pub fn new(inner: Arc<dyn SessionStorage>, index: Arc<ArtifactListingIndex>) -> Self {
        Self { inner, index }
    }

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
