use std::sync::Arc;

use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use tokio::sync::{broadcast, watch, Mutex};

use super::{ArtifactEventKind, ArtifactRecords, ArtifactStoreError};

const POLL_BATCH_LIMIT: usize = 256;

#[derive(Clone)]
pub(super) struct RemoteEventCursor {
    cursor: Arc<Mutex<Option<u64>>>,
}

impl RemoteEventCursor {
    pub(super) fn new(initial_seq: Option<u64>) -> Self {
        Self {
            cursor: Arc::new(Mutex::new(initial_seq)),
        }
    }

    pub(super) async fn poll(
        &self,
        records: &dyn ArtifactRecords,
        changes: &watch::Sender<u64>,
        removals: &broadcast::Sender<ArtifactId>,
    ) -> Result<usize, ArtifactStoreError> {
        let mut cursor = self.cursor.lock().await;
        let mut after_seq = match *cursor {
            Some(seq) => seq,
            None => {
                let latest = records.latest_event_seq().await?;
                *cursor = Some(latest);
                return Ok(0);
            }
        };
        let mut emitted = 0;
        loop {
            let batch = records
                .remote_events_after(after_seq, POLL_BATCH_LIMIT)
                .await?;
            after_seq = batch.last_seq;
            *cursor = Some(after_seq);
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
