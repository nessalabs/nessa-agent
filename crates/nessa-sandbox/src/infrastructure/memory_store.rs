use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, MutexGuard},
};

use nessa_deployment::{
    application::{Applied, Revision},
    Epoch, Fenced,
};

use crate::{
    application::{SandboxRecord, SandboxStore, SandboxStoreError, Stored},
    domain::SandboxId,
};

#[derive(Clone, Default)]
pub struct MemorySandboxStore {
    database: Arc<Mutex<Database>>,
}

#[derive(Default)]
struct Database {
    fence: u64,
    last_revision: u64,
    records: BTreeMap<SandboxId, Stored>,
}

impl MemorySandboxStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn same_database(&self) -> Self {
        self.clone()
    }

    fn database(&self) -> MutexGuard<'_, Database> {
        self.database
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl SandboxStore for MemorySandboxStore {
    fn raise(&self, epoch: Epoch) -> Result<Fenced, SandboxStoreError> {
        let mut database = self.database();
        database.fence = database.fence.max(epoch.get());
        Ok(epoch.against(database.fence))
    }

    fn load(&self, sandbox: &SandboxId) -> Result<Option<Stored>, SandboxStoreError> {
        Ok(self.database().records.get(sandbox).cloned())
    }

    fn list(&self) -> Result<Vec<Stored>, SandboxStoreError> {
        Ok(self.database().records.values().cloned().collect())
    }

    fn apply(
        &self,
        epoch: Epoch,
        sandbox: &SandboxId,
        expected: Option<Revision>,
        record: &SandboxRecord,
    ) -> Result<Applied, SandboxStoreError> {
        if &record.sandbox != sandbox || record.conversation != sandbox.conversation() {
            return Err(SandboxStoreError::Corrupt(format!(
                "record of {} for conversation {} written under {sandbox}",
                record.sandbox, record.conversation
            )));
        }
        let mut database = self.database();
        if epoch.against(database.fence) == Fenced::Deposed {
            return Ok(Applied::Deposed);
        }
        let current = database.records.get(sandbox).map(|stored| stored.revision);
        if current != expected {
            return Ok(Applied::Conflict);
        }
        database.last_revision += 1;
        let revision = Revision::new(database.last_revision);
        database.records.insert(
            sandbox.clone(),
            Stored {
                revision,
                record: record.clone(),
            },
        );
        Ok(Applied::Committed(revision))
    }

    fn remove(
        &self,
        epoch: Epoch,
        sandbox: &SandboxId,
        expected: Revision,
    ) -> Result<Applied, SandboxStoreError> {
        let mut database = self.database();
        if epoch.against(database.fence) == Fenced::Deposed {
            return Ok(Applied::Deposed);
        }
        if database.records.get(sandbox).map(|stored| stored.revision) != Some(expected) {
            return Ok(Applied::Conflict);
        }
        database.records.remove(sandbox);
        Ok(Applied::Committed(expected))
    }
}
