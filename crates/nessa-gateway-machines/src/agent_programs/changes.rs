use std::future::pending;

use futures_util::future::select_all;
use nessa_types::agents::runtimes::SnapshotId;
use tokio::sync::watch;

use super::ShownAgents;

pub struct ListingChanges {
    choices: Vec<watch::Receiver<u64>>,
    runtimes: watch::Receiver<()>,
    catalog: watch::Receiver<SnapshotId>,
}

impl ListingChanges {
    pub(super) fn of(shown: &ShownAgents) -> Self {
        Self {
            choices: shown.choice_changes(),
            runtimes: shown.runtimes.0.changes(),
            catalog: shown.gateway_catalog.changes(),
        }
    }

    pub async fn changed(&mut self) -> Result<(), watch::error::RecvError> {
        let choices = async {
            if self.choices.is_empty() {
                return pending().await;
            }
            let waits = self.choices.iter_mut();
            let waits = waits.map(|choice| Box::pin(choice.changed()));
            select_all(waits).await.0
        };
        tokio::select! {
            changed = choices => changed,
            changed = self.runtimes.changed() => changed,
            changed = self.catalog.changed() => changed,
        }
    }
}
