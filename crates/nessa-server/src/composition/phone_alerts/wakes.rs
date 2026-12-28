use super::sees::OwnerSees;
use async_trait::async_trait;
use nessa_away::application::Handovers;
use nessa_conversation::application::RememberedRules;
use nessa_gateway::product::ProductRouteState;
use nessa_gateway_machines::phone_alerts::SomethingChanged;
use nessa_sdk::sessions::{ChangeWatchState, CommittedChangeWatch};
use std::{future::pending, sync::Arc};
use tokio::sync::{watch, Notify};

pub(super) struct Wakes {
    committed: Option<CommittedChangeWatch>,
    reviews: Option<Arc<dyn RememberedRules>>,
    seen_review: u64,
    app_reviews: Option<watch::Receiver<()>>,
    offered: Arc<Notify>,
}

impl Wakes {
    pub(super) fn of(
        product: &ProductRouteState,
        handovers: Option<&Arc<Handovers>>,
        sees: &Arc<OwnerSees>,
    ) -> Self {
        let offered = Arc::new(Notify::new());
        if let Some(handovers) = handovers {
            let (offered, sees) = (offered.clone(), Arc::downgrade(sees));
            handovers.on_change(move || {
                if let Some(sees) = sees.upgrade() {
                    sees.offers_changed();
                }
                offered.notify_one();
            });
        }
        let records = product.reads.record_watches.as_ref();
        let reviews = product.conversation.permission_rules.clone();
        Self {
            committed: records.and_then(|records| records.watch_any().ok()),
            seen_review: reviews.as_ref().map_or(0, |reviews| reviews.current().0),
            reviews,
            app_reviews: product
                .conversation
                .service
                .as_ref()
                .map(|chats| chats.app_review_changes()),
            offered,
        }
    }
}

async fn committed(watch: &mut Option<CommittedChangeWatch>) -> ChangeWatchState {
    match watch {
        Some(watch) => watch.changed().await,
        None => pending().await,
    }
}

async fn reviewed(reviews: Option<&dyn RememberedRules>, seen: u64) -> u64 {
    match reviews {
        Some(reviews) => {
            reviews.wait_after(seen).await;
            reviews.current().0
        }
        None => pending().await,
    }
}

async fn app_reviewed(changes: &mut Option<watch::Receiver<()>>) -> bool {
    match changes {
        Some(changes) => changes.changed().await.is_ok(),
        None => pending().await,
    }
}

#[async_trait]
impl SomethingChanged for Wakes {
    async fn next(&mut self) {
        tokio::select! {
            state = committed(&mut self.committed) => {
                if state == ChangeWatchState::Closed {
                    self.committed = None;
                }
            }
            seen = reviewed(self.reviews.as_deref(), self.seen_review) => self.seen_review = seen,
            open = app_reviewed(&mut self.app_reviews) => {
                if !open {
                    self.app_reviews = None;
                }
            }
            () = self.offered.notified() => {}
        }
    }
}
