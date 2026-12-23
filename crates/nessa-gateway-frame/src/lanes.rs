use std::sync::Arc;

use nessa_product_values::ProductLane;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LaneSizes {
    pub requests: usize,
    pub controls: usize,
    pub record_reads: usize,
    pub upload_begins: usize,
    pub artifact_reads: usize,
    pub change_reads: usize,
    pub deletions: usize,
}

#[derive(Clone)]
pub struct Lanes {
    requests: Arc<Semaphore>,
    controls: Arc<Semaphore>,
    record_reads: Arc<Semaphore>,
    upload_begins: Arc<Semaphore>,
    artifact_reads: Arc<Semaphore>,
    change_reads: Arc<Semaphore>,
    deletions: Arc<Semaphore>,
}

impl Lanes {
    pub fn new(sizes: LaneSizes) -> Self {
        let pool = |places| Arc::new(Semaphore::new(places));
        Self {
            requests: pool(sizes.requests),
            controls: pool(sizes.controls),
            record_reads: pool(sizes.record_reads),
            upload_begins: pool(sizes.upload_begins),
            artifact_reads: pool(sizes.artifact_reads),
            change_reads: pool(sizes.change_reads),
            deletions: pool(sizes.deletions),
        }
    }

    pub fn pool(&self, lane: ProductLane) -> Option<&Arc<Semaphore>> {
        match lane {
            ProductLane::Requests => Some(&self.requests),
            ProductLane::Controls => Some(&self.controls),
            ProductLane::RecordReads => Some(&self.record_reads),
            ProductLane::AppCalls => None,
            ProductLane::Deletions => Some(&self.deletions),
            ProductLane::UploadBegins => Some(&self.upload_begins),
            ProductLane::ArtifactReads => Some(&self.artifact_reads),
            ProductLane::ChangeReads => Some(&self.change_reads),
        }
    }

    pub fn requests(&self) -> &Arc<Semaphore> {
        &self.requests
    }

    pub fn record_reads(&self) -> &Arc<Semaphore> {
        &self.record_reads
    }

    pub const fn limit_id(lane: ProductLane) -> &'static str {
        match lane {
            ProductLane::Requests => "server.requests",
            ProductLane::Controls => "server.controls",
            ProductLane::RecordReads => "server.record_reads",
            ProductLane::AppCalls => "socket.app_calls",
            ProductLane::Deletions => "server.deletions",
            ProductLane::UploadBegins => "server.upload_begins",
            ProductLane::ArtifactReads => "server.artifact_reads",
            ProductLane::ChangeReads => "server.change_reads",
        }
    }

    pub fn take(&self, lane: ProductLane) -> Result<Place, LaneFull> {
        let Some(pool) = self.pool(lane) else {
            return Ok(Place(None));
        };
        match pool.clone().try_acquire_owned() {
            Ok(permit) => Ok(Place(Some(permit))),
            Err(_) => Err(LaneFull {
                limit_id: Self::limit_id(lane),
            }),
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn replace(&mut self, lane: ProductLane, pool: Arc<Semaphore>) {
        match lane {
            ProductLane::Requests => self.requests = pool,
            ProductLane::Controls => self.controls = pool,
            ProductLane::RecordReads => self.record_reads = pool,
            ProductLane::AppCalls => panic!("the app-call lane has no pool here"),
            ProductLane::Deletions => self.deletions = pool,
            ProductLane::UploadBegins => self.upload_begins = pool,
            ProductLane::ArtifactReads => self.artifact_reads = pool,
            ProductLane::ChangeReads => self.change_reads = pool,
        }
    }
}

#[derive(Debug)]
pub struct Place(Option<OwnedSemaphorePermit>);

impl Place {
    #[cfg(any(test, feature = "test-support"))]
    pub fn unmetered() -> Self {
        Self(None)
    }

    pub fn into_permit(self) -> Option<OwnedSemaphorePermit> {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LaneFull {
    pub limit_id: &'static str,
}
