use std::sync::Arc;

use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use tokio::sync::{broadcast, watch, Mutex};

use super::{ArtifactEventKind, ArtifactRecords, ArtifactStoreError, EventCursor};

const POLL_BATCH_LIMIT: usize = 256;

#[derive(Clone)]
pub(super) struct RemoteEventCursor {
    cursor: Arc<Mutex<Option<EventCursor>>>,
}

impl RemoteEventCursor {
    pub(super) fn new(initial: Option<EventCursor>) -> Self {
        Self {
            cursor: Arc::new(Mutex::new(initial)),
        }
    }

    pub(super) async fn poll(
        &self,
        records: &dyn ArtifactRecords,
        changes: &watch::Sender<u64>,
        removals: &broadcast::Sender<ArtifactId>,
        reconciliations: &watch::Sender<u64>,
    ) -> Result<usize, ArtifactStoreError> {
        let mut cursor = self.cursor.lock().await;
        let mut after = match *cursor {
            Some(pos) => pos,
            None => {
                let latest = records.latest_event_cursor().await?;
                *cursor = Some(latest);
                reconciliations.send_modify(|told| *told = told.wrapping_add(1));
                changes.send_modify(|told| *told = told.wrapping_add(1));
                return Ok(0);
            }
        };
        let mut emitted = 0;
        loop {
            let batch = records.remote_events_after(after, POLL_BATCH_LIMIT).await?;
            after = batch.last_cursor;
            *cursor = Some(after);
            if batch.lagged {
                tracing::warn!(
                    xid = after.xid,
                    seq = after.seq,
                    "artifact event cursor lagged behind pruned history; requesting reconciliation"
                );
                reconciliations.send_modify(|told| *told = told.wrapping_add(1));
                changes.send_modify(|told| *told = told.wrapping_add(1));
            }
            let mut batch_emitted = 0;
            for event in batch.events {
                batch_emitted += 1;
                if event.kind == ArtifactEventKind::Removed {
                    if let Some(id) = event.artifact_id {
                        let _nobody_listens = removals.send(id);
                    }
                }
            }
            if batch_emitted > 0 {
                emitted += batch_emitted;
                changes.send_modify(|told| *told = told.wrapping_add(1));
            }
            if !batch.has_more {
                break;
            }
        }
        Ok(emitted)
    }
}

pub(super) async fn poll_loop(store: super::ArtifactStore, interval: std::time::Duration) {
    loop {
        nessa_timer::clock::sleep(interval).await;
        if let Err(error) = store.poll_remote_events().await {
            tracing::warn!(%error, "remote artifact events could not be polled");
        }
    }
}

pub(super) async fn sweep_loop(store: super::ArtifactStore, interval: std::time::Duration) {
    loop {
        match store.sweep().await {
            Ok(0) => {}
            Ok(left) => {
                tracing::warn!(left, "artifact files no version names could not be removed")
            }
            Err(error) => tracing::warn!(%error, "artifact files were not swept"),
        }
        nessa_timer::clock::sleep(interval).await;
    }
}

const SWEEP_LIST_PAGE: usize = 1_000;

pub(super) async fn sweep_pages(
    bytes: &dyn super::ArtifactBytes,
    records: &dyn super::ArtifactRecords,
    read_pinned: impl Fn() -> std::collections::HashSet<crate::domain::BlobName>,
    now_ms: u64,
    grace_ms: u64,
) -> Result<usize, super::ArtifactStoreError> {
    let mut left = 0;
    let mut after: Option<String> = None;
    loop {
        let page = bytes.list_page(after.as_deref(), SWEEP_LIST_PAGE).await?;
        let pinned = read_pinned();
        let named = records.named_blobs().await?;
        for super::ListedBlob { blob, modified_ms } in page.blobs {
            if pinned.contains(&blob) || named.contains(&blob) {
                continue;
            }
            if grace_ms > 0
                && modified_ms.is_none_or(|modified| now_ms.saturating_sub(modified) < grace_ms)
            {
                continue;
            }
            match bytes.remove(blob).await {
                Ok(()) | Err(super::BytesError::Missing) => {}
                Err(error) => {
                    tracing::warn!(%blob, %error, "removed artifact file stayed on disk");
                    left += 1;
                }
            }
        }
        match page.next {
            Some(token) => after = Some(token),
            None => return Ok(left),
        }
    }
}
