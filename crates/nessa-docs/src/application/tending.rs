use super::{CellWorker, LiveDocs};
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
