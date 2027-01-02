use crate::application::LiveDocs;
use crate::domain::DocId;
use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use std::sync::Arc;
use tokio::sync::{
    broadcast::{error::RecvError, Receiver},
    watch,
};

pub async fn follow_removals(docs: Arc<LiveDocs>, mut removals: Receiver<ArtifactId>) {
    loop {
        match removals.recv().await {
            Ok(artifact) => {
                let doc = DocId::new(artifact.to_string());
                if let Err(refusal) = docs.removed(&doc).await {
                    tracing::warn!(%doc, ?refusal, "a deleted document waits for the next look");
                }
            }
            Err(RecvError::Lagged(missed)) => {
                tracing::warn!(missed, "deleted documents wait for reconciliation");
                docs.reconcile_removals().await;
            }
            Err(RecvError::Closed) => return,
        }
    }
}

pub async fn follow_removals_with_reconcile(
    docs: Arc<LiveDocs>,
    mut removals: Receiver<ArtifactId>,
    mut reconciliations: watch::Receiver<u64>,
) {
    let mut watch_open = true;
    docs.reconcile_removals().await;
    loop {
        tokio::select! {
            received = removals.recv() => match received {
                Ok(artifact) => {
                    let doc = DocId::new(artifact.to_string());
                    if let Err(refusal) = docs.removed(&doc).await {
                        tracing::warn!(%doc, ?refusal, "a deleted document waits for the next look");
                    }
                }
                Err(RecvError::Lagged(missed)) => {
                    tracing::warn!(missed, "deleted documents wait for reconciliation");
                    docs.reconcile_removals().await;
                }
                Err(RecvError::Closed) => return,
            },
            reconcile = async {
                if watch_open {
                    reconciliations.changed().await
                } else {
                    std::future::pending().await
                }
            } => match reconcile {
                Ok(()) => docs.reconcile_removals().await,
                Err(_) => watch_open = false,
            }
        }
    }
}
