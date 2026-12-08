use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use futures_util::future::BoxFuture;
use nessa_deployment::application::Revision;
use nessa_deployment::LeaseTerm;
use nessa_postgres::PostgresLease;
use nessa_timer::clock::Instant;

use crate::application::{EpochError, EpochView};

pub type TermRead =
    Arc<dyn Fn() -> BoxFuture<'static, Result<Option<LeaseTerm>, EpochError>> + Send + Sync>;

pub struct CachedTerm {
    read: TermRead,
    ttl: Duration,
    wakes: Option<Mutex<Receiver<Revision>>>,
    cached: tokio::sync::Mutex<Option<(LeaseTerm, Instant)>>,
}

impl CachedTerm {
    pub fn new(read: TermRead, ttl: Duration, wakes: Option<Receiver<Revision>>) -> Self {
        Self {
            read,
            ttl,
            wakes: wakes.map(Mutex::new),
            cached: tokio::sync::Mutex::new(None),
        }
    }

    pub fn hosted(
        lease: Arc<PostgresLease>,
        ttl: Duration,
        wakes: Option<Receiver<Revision>>,
    ) -> Self {
        let read: TermRead = Arc::new(move || {
            let lease = Arc::clone(&lease);
            Box::pin(async move {
                lease
                    .read_term()
                    .await
                    .map_err(|error| EpochError::Unavailable(error.to_string()))
            })
        });
        Self::new(read, ttl, wakes)
    }

    pub fn local(
        read_local_term: impl Fn() -> std::io::Result<Option<LeaseTerm>> + Send + Sync + 'static,
    ) -> Self {
        let reader = Arc::new(read_local_term);
        let read: TermRead = Arc::new(move || {
            let reader = Arc::clone(&reader);
            Box::pin(async move {
                tokio::task::spawn_blocking(move || reader())
                    .await
                    .map_err(|error| EpochError::Unavailable(error.to_string()))?
                    .map_err(|error| EpochError::Unavailable(error.to_string()))
            })
        });
        Self::new(read, Duration::ZERO, None)
    }

    fn woken(&self) -> bool {
        let Some(wakes) = &self.wakes else {
            return false;
        };
        let wakes = wakes
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut woken = false;
        while wakes.try_recv().is_ok() {
            woken = true;
        }
        woken
    }

    async fn load(&self, force: bool) -> Result<Option<LeaseTerm>, EpochError> {
        let mut cached = self.cached.lock().await;
        let woken = self.woken();
        if let Some((term, at)) = *cached {
            if !force && !woken && nessa_timer::clock::now() < at + self.ttl {
                return Ok(Some(term));
            }
        }
        let read = (self.read)().await?;
        let kept = match (read, *cached) {
            (None, _) => None,
            (Some(fresh), Some((old, _)))
                if fresh.store == old.store && fresh.epoch < old.epoch =>
            {
                Some(old)
            }
            (Some(fresh), _) => Some(fresh),
        };
        *cached = kept.map(|term| (term, nessa_timer::clock::now()));
        Ok(kept)
    }
}

#[async_trait]
impl EpochView for CachedTerm {
    async fn current(&self) -> Result<Option<LeaseTerm>, EpochError> {
        self.load(false).await
    }

    async fn refresh(&self) -> Result<Option<LeaseTerm>, EpochError> {
        self.load(true).await
    }
}
