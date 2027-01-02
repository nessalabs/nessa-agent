use crate::core::{Dataset, RunError};
use nessa_conversation_stores::infrastructure::LocalBackgroundTasks;
use std::path::Path;

pub(super) fn open(root: &Path) -> Result<LocalBackgroundTasks, RunError> {
    let path = root.join("background-tasks.sqlite3");
    LocalBackgroundTasks::open(&path)
        .map_err(|cause| RunError::opening(Dataset::BackgroundTasks, &path, cause))
}
