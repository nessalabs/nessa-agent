use super::{ports::VersionRefusal, CellWorker, LiveDocs};
use crate::domain::DocId;
use nessa_timer::clock;
use std::sync::Arc;
use std::time::Duration;

pub const TEND_EVERY: Duration = Duration::from_secs(5);
const LIST_AGAIN_AFTER: Duration = Duration::from_secs(60);

pub async fn keep_tended(docs: Arc<LiveDocs>) {
    tokio::join!(recovering(&docs), tending(&docs));
}

pub async fn keep_cell_leases(docs: Arc<LiveDocs>, worker: Arc<CellWorker>, every: Duration) {
    loop {
        clock::sleep(every).await;
        let (_, evicted) = worker.renew_all_with_epochs().await;
        for (doc, epoch) in evicted {
            docs.evict_room_if_epoch(&doc, epoch).await;
        }
    }
}

impl LiveDocs {
    pub async fn reconcile_removals(&self) {
        let open: Vec<DocId> = self.slots().keys().cloned().collect();
        for doc in open {
            if matches!(
                self.ports.versions.newest(&doc).await,
                Err(VersionRefusal::Gone)
            ) {
                if let Err(refusal) = self.removed(&doc).await {
                    tracing::warn!(%doc, ?refusal, "a deleted document waits for the next look");
                }
            }
        }
    }
}

async fn recovering(docs: &Arc<LiveDocs>) {
    while docs.recover().await.is_err() {
        clock::sleep(LIST_AGAIN_AFTER).await;
    }
}

async fn tending(docs: &Arc<LiveDocs>) {
    loop {
        clock::sleep(TEND_EVERY).await;
        docs.enqueue_tick();
    }
}
