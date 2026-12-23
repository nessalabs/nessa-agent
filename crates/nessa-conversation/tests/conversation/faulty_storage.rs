use nessa_sdk::application::agent_execution::sessions::{
    CommittedSession, SessionChange, SessionLoad, SessionSaveGeneration, SessionSaveReceipt,
    SessionSaveUnit, SessionStorage, SessionStorageLease, StorageError, StorageFuture,
};
use nessa_sdk::domain::agent_execution::executions::InvocationStage;
use nessa_sdk::domain::agent_execution::sessions::SessionId;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

#[derive(Clone)]
pub(super) enum Fault {
    DiesAfterTheReport { died: Arc<AtomicBool> },
    RefusesOneSettlement { refused: Arc<AtomicBool> },
}

pub(super) struct FaultyStorage {
    pub(super) fault: Fault,
    pub(super) inner: Arc<dyn SessionStorage>,
}
impl SessionStorage for FaultyStorage {
    fn read_committed(&self, id: SessionId) -> StorageFuture<'_, Option<CommittedSession>> {
        self.inner.read_committed(id)
    }
    fn open(&self, id: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
        Box::pin(async move {
            Ok(Box::new(FaultyLease {
                fault: self.fault.clone(),
                inner: self.inner.open(id).await?,
            }) as Box<dyn SessionStorageLease>)
        })
    }
}

struct FaultyLease {
    fault: Fault,
    inner: Box<dyn SessionStorageLease>,
}
impl SessionStorageLease for FaultyLease {
    fn load(&self) -> StorageFuture<'_, SessionLoad> {
        self.inner.load()
    }
    fn save_changes(
        &self,
        binding: SessionSaveGeneration,
        units: Vec<SessionSaveUnit>,
    ) -> StorageFuture<'_, SessionSaveReceipt> {
        let mut changes = units.iter().flat_map(SessionSaveUnit::changes);
        match &self.fault {
            Fault::DiesAfterTheReport { died } => {
                let reports =
                    changes.any(|change| matches!(change, SessionChange::ProviderReport { .. }));
                Box::pin(async move {
                    if died.load(Ordering::SeqCst) {
                        return Err(StorageError::Io("the process died".into()));
                    }
                    let saved = self.inner.save_changes(binding, units).await;
                    died.fetch_or(reports, Ordering::SeqCst);
                    saved
                })
            }
            Fault::RefusesOneSettlement { refused } => {
                let settles = changes.any(|change| {
                    matches!(change, SessionChange::SchedulingTransition { event, .. }
                        if event.stage == InvocationStage::Settled)
                });
                if settles && !refused.swap(true, Ordering::SeqCst) {
                    return Box::pin(async { Err(StorageError::Busy) });
                }
                self.inner.save_changes(binding, units)
            }
        }
    }
    fn erase(&self) -> StorageFuture<'_, ()> {
        self.inner.erase()
    }
}
