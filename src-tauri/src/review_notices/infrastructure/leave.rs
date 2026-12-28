use std::time::Duration;

use tauri::{AppHandle, Manager};

use crate::composition::ShellDeps;

const LEAVING: Duration = Duration::from_secs(2);

pub(crate) fn leave_before_exit(app: &AppHandle) {
    if let Some(deps) = app.try_state::<ShellDeps>() {
        deps.review_notices.leave(LEAVING);
    }
}
