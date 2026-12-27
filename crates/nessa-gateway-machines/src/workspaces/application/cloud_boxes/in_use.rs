use super::CloudBoxes;
use crate::workspaces::domain::{CloudBoxError, CloudBoxId, CloudBoxRecord, CloudBoxState};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError, Weak},
};
use workspace_sdk::ports::IConnection;

pub struct Reached {
    pub connection: Arc<dyn IConnection>,
    pub was_in_use: bool,
}

#[derive(Default)]
pub(super) struct InUse(Mutex<HashMap<String, Weak<dyn IConnection>>>);

impl InUse {
    fn all(&self) -> MutexGuard<'_, HashMap<String, Weak<dyn IConnection>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn is(&self, box_id: &CloudBoxId, connection: &Arc<dyn IConnection>) {
        let mut all = self.all();
        all.retain(|_, one| one.strong_count() > 0);
        all.insert(box_id.as_str().to_owned(), Arc::downgrade(connection));
    }

    pub(super) fn ends(&self, box_id: &CloudBoxId) {
        self.all().remove(box_id.as_str());
    }

    fn ends_with(&self, box_id: &CloudBoxId, connection: &Arc<dyn IConnection>) {
        let lost = Arc::downgrade(connection);
        self.all()
            .retain(|id, one| id != box_id.as_str() || !one.ptr_eq(&lost));
    }

    pub(super) fn follows(&self, record: &CloudBoxRecord) {
        if !record.stays() || record.state() != CloudBoxState::Running {
            self.ends(&record.box_id);
        }
    }

    fn of(&self, box_id: &CloudBoxId) -> Option<Arc<dyn IConnection>> {
        self.all().get(box_id.as_str()).and_then(Weak::upgrade)
    }
}

impl CloudBoxes {
    pub async fn reach(&self, box_id: &CloudBoxId, who: &str) -> Result<Reached, CloudBoxError> {
        let lock = self.box_lock(box_id).await;
        let _held = lock.lock().await;
        let record = self.known(box_id)?;
        if let Some(connection) = self.still_in_use(&record).await {
            return Ok(Reached {
                connection,
                was_in_use: true,
            });
        }
        let (_, connection) = self.woken(record, "thread_needs_it", who).await?;
        self.in_use.is(box_id, &connection);
        Ok(Reached {
            connection,
            was_in_use: false,
        })
    }

    pub fn lost(&self, box_id: &CloudBoxId, connection: &Arc<dyn IConnection>) {
        self.in_use.ends_with(box_id, connection);
    }

    async fn still_in_use(&self, record: &CloudBoxRecord) -> Option<Arc<dyn IConnection>> {
        let connection = self.in_use.of(&record.box_id)?;
        let (_, signed_in) = self.load_connection(record.cloud).await.ok()?;
        if signed_in.account_name() != record.account {
            self.in_use.ends(&record.box_id);
            return None;
        }
        Some(connection)
    }
}
