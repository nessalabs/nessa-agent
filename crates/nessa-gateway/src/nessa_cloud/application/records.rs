use std::sync::Arc;

use tokio::sync::Mutex;

use super::{CloudSignInStore, StoreError};
use crate::nessa_cloud::domain::KeptSignIns;

#[derive(Clone)]
pub(super) struct SignInRecords {
    store: Arc<dyn CloudSignInStore>,
    one_change: Arc<Mutex<()>>,
}

impl SignInRecords {
    pub fn new(store: Arc<dyn CloudSignInStore>) -> Self {
        Self {
            store,
            one_change: Arc::default(),
        }
    }

    pub async fn read(&self, generation: u64) -> Result<KeptSignIns, StoreError> {
        self.store.load(generation).await
    }

    pub async fn change(
        &self,
        generation: u64,
        change: impl FnOnce(KeptSignIns) -> KeptSignIns + Send,
    ) -> Result<KeptSignIns, StoreError> {
        let _one = self.one_change.lock().await;
        let before = self.store.load(generation).await?;
        let after = change(before.clone());
        if after != before {
            self.store.save(generation, &after).await?;
        }
        Ok(after)
    }
}
