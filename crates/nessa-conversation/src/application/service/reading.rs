pub(super) mod activity;
pub(super) mod changes;
pub(super) mod event_read;
pub(super) mod history;
pub(super) mod list_feed;
pub(super) mod listing;
pub(super) mod project_folder;
pub(super) mod project_view;
pub(super) mod summaries;
pub mod transcript;
pub(super) mod views;

use std::sync::Arc;
use tokio::sync::oneshot;

pub(super) struct ReadingState {
    changes: Option<Arc<nessa_changes::application::ChangesService>>,
    changes_audit: Option<Arc<dyn crate::application::ChangesAudit>>,
    project_files: Option<Arc<nessa_changes::application::ProjectFiles>>,
    turns: Option<Arc<nessa_changes::application::TurnChanges>>,
    drain: std::sync::Mutex<Option<oneshot::Sender<()>>>,
}

impl ReadingState {
    pub(super) fn new(
        changes: Option<Arc<nessa_changes::application::ChangesService>>,
        changes_audit: Option<Arc<dyn crate::application::ChangesAudit>>,
        project_files: Option<Arc<nessa_changes::application::ProjectFiles>>,
        turns: Option<Arc<nessa_changes::application::TurnChanges>>,
    ) -> Self {
        Self {
            changes,
            changes_audit,
            project_files,
            turns,
            drain: std::sync::Mutex::new(None),
        }
    }

    pub(super) fn turns(&self) -> Option<Arc<nessa_changes::application::TurnChanges>> {
        self.turns.clone()
    }

    pub(super) fn changes(&self) -> Option<Arc<nessa_changes::application::ChangesService>> {
        self.changes.clone()
    }
}
