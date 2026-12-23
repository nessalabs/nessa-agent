use std::sync::Arc;

use nessa_telemetry::Run;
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
        change: impl FnOnce(KeptSignIns) -> KeptSignIns + Send + 'static,
    ) -> Result<KeptSignIns, StoreError> {
        let one = self.one_change.clone().lock_owned().await;
        let store = self.store.clone();
        let whole = tokio::spawn(Run::here().carry(async move {
            let _one = one;
            let before = store.load(generation).await?;
            let after = change(before.clone());
            if after != before {
                store.save(generation, &after).await?;
            }
            Ok(after)
        }));
        whole.await.map_err(|_| StoreError::Unavailable)?
    }
}
