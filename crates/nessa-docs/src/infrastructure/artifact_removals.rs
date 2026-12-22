use crate::application::LiveDocs;
use crate::domain::DocId;
use nessa_sdk::application::agent_execution::sessions::ArtifactId;
use std::sync::Arc;
use tokio::sync::broadcast::{error::RecvError, Receiver};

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
                tracing::warn!(missed, "deleted documents wait for the next look");
            }
            Err(RecvError::Closed) => return,
        }
    }
}
