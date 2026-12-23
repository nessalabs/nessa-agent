use std::sync::{Arc, Mutex as StdMutex, MutexGuard, PoisonError};

use nessa_telemetry::Run;
use tokio::sync::Mutex;

use super::{CloudSignInStore, StoreError};
use crate::nessa_cloud::domain::{KeptSignIns, News};

#[derive(Clone)]
pub(super) struct SignInRecords {
    store: Arc<dyn CloudSignInStore>,
    one_change: Arc<Mutex<()>>,
    unwritten: Arc<StdMutex<Vec<News>>>,
}

impl SignInRecords {
    pub fn new(store: Arc<dyn CloudSignInStore>) -> Self {
        Self {
            store,
            one_change: Arc::default(),
            unwritten: Arc::default(),
        }
    }

    fn unwritten(&self) -> MutexGuard<'_, Vec<News>> {
        self.unwritten
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub fn learns(&self, news: News) {
        self.unwritten().push(news);
    }

    pub async fn read(&self, generation: u64) -> Result<KeptSignIns, StoreError> {
        let _one = self.one_change.lock().await;
        let stored = self.store.load(generation).await?;
        Ok(self.unwritten().iter().fold(stored, KeptSignIns::knows))
    }

    pub async fn writes_the_news(&self, generation: u64) -> Result<(), StoreError> {
        if self.unwritten().is_empty() {
            return Ok(());
        }
        self.change(generation, |kept| kept).await.map(drop)
    }

    pub async fn change(
        &self,
        generation: u64,
        change: impl FnOnce(KeptSignIns) -> KeptSignIns + Send + 'static,
    ) -> Result<KeptSignIns, StoreError> {
        let one = self.one_change.clone().lock_owned().await;
        let records = self.clone();
        let whole = tokio::spawn(Run::here().carry(async move {
            let _one = one;
            let stored = records.store.load(generation).await?;
            let news = records.unwritten().clone();
            let known = news.iter().fold(stored.clone(), KeptSignIns::knows);
            let after = change(known);
            if after != stored {
                records.saves(generation, &after).await?;
            }
            records.unwritten().drain(..news.len());
            Ok(after)
        }));
        whole.await.map_err(|_| StoreError::Unavailable)?
    }

    async fn saves(&self, generation: u64, after: &KeptSignIns) -> Result<(), StoreError> {
        let Err(problem) = self.store.save(generation, after).await else {
            return Ok(());
        };
        match self.store.load(generation).await {
            Ok(now) if now == *after => Ok(()),
            _ => Err(problem),
        }
    }
}
