use super::{LocalStoreError, Registry, RegistryFile};
use std::sync::atomic::Ordering;

impl RegistryFile {
    pub(super) fn publish_revision(&self, revision: u64) {
        if let Ok(mut subscribers) = self.subscribers.lock() {
            subscribers.retain(|subscriber| subscriber.send(revision).is_ok());
        }
    }

    pub(super) fn publish_snapshot(&self, registry: Registry) -> Result<(), LocalStoreError> {
        let mut published = self.published.write().map_err(|_| {
            self.healthy.store(false, Ordering::Release);
            LocalStoreError::Corrupt
        })?;
        *published = Some(registry);
        self.owe_person_links();
        Ok(())
    }
}
