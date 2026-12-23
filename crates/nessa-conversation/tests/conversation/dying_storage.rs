//! Session storage that keeps nothing after an agent's report on its turn, as if
//! the process had died there.
use nessa_sdk::application::agent_execution::sessions::{
    CommittedSession, SessionChange, SessionLoad, SessionSaveGeneration, SessionSaveReceipt,
    SessionSaveUnit, SessionStorage, SessionStorageLease, StorageError, StorageFuture,
};
use nessa_sdk::domain::agent_execution::sessions::SessionId;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

pub struct DiesAfterTheReport {
    pub died: Arc<AtomicBool>,
    pub inner: Arc<dyn SessionStorage>,
}
impl SessionStorage for DiesAfterTheReport {
    fn read_committed(&self, id: SessionId) -> StorageFuture<'_, Option<CommittedSession>> {
        self.inner.read_committed(id)
    }
    fn open(&self, id: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
        Box::pin(async move {
            Ok(Box::new(DyingLease {
                died: self.died.clone(),
                inner: self.inner.open(id).await?,
            }) as Box<dyn SessionStorageLease>)
        })
    }
}

struct DyingLease {
    died: Arc<AtomicBool>,
    inner: Box<dyn SessionStorageLease>,
}
impl SessionStorageLease for DyingLease {
    fn load(&self) -> StorageFuture<'_, SessionLoad> {
        self.inner.load()
    }
    fn save_changes(
        &self,
        binding: SessionSaveGeneration,
        units: Vec<SessionSaveUnit>,
    ) -> StorageFuture<'_, SessionSaveReceipt> {
        let reports = units
            .iter()
            .flat_map(SessionSaveUnit::changes)
            .any(|change| matches!(change, SessionChange::ProviderReport { .. }));
        Box::pin(async move {
            if self.died.load(Ordering::SeqCst) {
                return Err(StorageError::Io("the process died".into()));
            }
            let saved = self.inner.save_changes(binding, units).await;
            self.died.fetch_or(reports, Ordering::SeqCst);
            saved
        })
    }
    fn erase(&self) -> StorageFuture<'_, ()> {
        self.inner.erase()
    }
}
