pub(super) mod activity;
pub(super) mod changes;
pub(super) mod event_read;
pub(super) mod history;
pub(super) mod list_feed;
pub(super) mod listing;
pub(super) mod project_view;
pub(super) mod summaries;
pub mod transcript;
pub(super) mod views;

use std::sync::Arc;
use tokio::sync::oneshot;

pub(super) struct ReadingState {
    changes: Option<Arc<nessa_changes::application::ChangesService>>,
    changes_audit: Option<Arc<dyn crate::application::ChangesAudit>>,
    drain: std::sync::Mutex<Option<oneshot::Sender<()>>>,
}

impl ReadingState {
    pub(super) fn new(
        changes: Option<Arc<nessa_changes::application::ChangesService>>,
        changes_audit: Option<Arc<dyn crate::application::ChangesAudit>>,
    ) -> Self {
        Self {
            changes,
            changes_audit,
            drain: std::sync::Mutex::new(None),
        }
    }
}
