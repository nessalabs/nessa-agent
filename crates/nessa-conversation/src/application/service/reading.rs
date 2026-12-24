pub(super) mod activity;
pub(super) mod changes;
pub(super) mod event_read;
pub(super) mod history;
pub(super) mod list_feed;
pub(super) mod listing;
pub(super) mod summaries;
pub(crate) mod transcript;
pub(super) mod views;

use std::sync::{Arc, OnceLock};
use tokio::sync::oneshot;

pub(super) struct ReadingState {
    /// What changed in each conversation's repository; unbound, every
    /// changes call is refused as unavailable.
    changes: OnceLock<Arc<nessa_changes::application::ChangesService>>,
    /// Acknowledges each person's changes decision before it is served.
    /// Unbound refuses every changes command.
    changes_audit: OnceLock<Arc<dyn crate::application::ChangesAudit>>,
    /// Releases the admission a drain holds closed (`gateway.drain`), while
    /// one does.
    drain: std::sync::Mutex<Option<oneshot::Sender<()>>>,
}

impl ReadingState {
    pub(super) fn new() -> Self {
        Self {
            changes: OnceLock::new(),
            changes_audit: OnceLock::new(),
            drain: std::sync::Mutex::new(None),
        }
    }
}
