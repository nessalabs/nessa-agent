use tauri::State;

use crate::composition::HostDependencies;
use crate::permission_grant::application::{DragFailure, GrantStatus};
use crate::permission_grant::domain::{GuideView, Permission};

#[tauri::command]
pub(crate) async fn permission_grant_status(
    permission: Permission,
    deps: State<'_, HostDependencies>,
) -> Result<GrantStatus, String> {
    let session = deps.permission_grants.session.clone();
    tauri::async_runtime::spawn_blocking(move || session.status(permission))
        .await
        .map_err(|error| format!("permission status stopped: {error}"))
}

#[tauri::command]
pub(crate) async fn permission_grant_open(
    permission: Permission,
    deps: State<'_, HostDependencies>,
) -> Result<GrantStatus, String> {
    let session = deps.permission_grants.session.clone();
    tauri::async_runtime::spawn_blocking(move || session.open(permission))
        .await
        .map_err(|error| format!("permission guide stopped: {error}"))
}

#[tauri::command]
pub(crate) fn permission_grant_close(deps: State<'_, HostDependencies>) {
    deps.permission_grants.session.close();
}

#[tauri::command]
pub(crate) fn permission_guide_drag(deps: State<'_, HostDependencies>) -> Result<(), DragFailure> {
    let grants = &deps.permission_grants;
    grants.session.drag(grants.drag.as_ref())
}

#[tauri::command]
pub(crate) fn permission_guide_view(deps: State<'_, HostDependencies>) -> Option<GuideView> {
    deps.permission_grants.session.view()
}
