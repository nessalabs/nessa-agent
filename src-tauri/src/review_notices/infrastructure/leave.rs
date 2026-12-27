use std::time::Duration;

use tauri::AppHandle;

use crate::composition;

const LEAVING: Duration = Duration::from_secs(2);

pub(crate) fn leave_before_exit(app: &AppHandle) {
    if let Some(deps) = composition::resolve(app) {
        deps.review_notices.leave(LEAVING);
    }
}
