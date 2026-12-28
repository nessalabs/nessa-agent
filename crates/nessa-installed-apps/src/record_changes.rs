use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use nessa_types::app_identity::ExtensionAppId;
use tokio::sync::watch;

#[derive(Clone, Default)]
pub(super) struct RecordChanges(Arc<Mutex<HashMap<ExtensionAppId, watch::Sender<u64>>>>);

impl RecordChanges {
    pub(super) fn watch(&self, app: &ExtensionAppId) -> watch::Receiver<u64> {
        let mut apps = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        apps.retain(|_, changes| changes.receiver_count() > 0);
        apps.entry(app.clone())
            .or_insert_with(|| watch::Sender::new(0))
            .subscribe()
    }

    pub(super) fn changed(&self, app: &ExtensionAppId) {
        let apps = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(changes) = apps.get(app) {
            changes.send_modify(|count| *count = count.wrapping_add(1));
        }
    }
}
